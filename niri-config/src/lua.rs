use std::cell::RefCell;
use std::collections::HashSet;
use std::error::Error;
use std::fmt;
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use miette::Diagnostic;
use mlua::{HookTriggers, Lua, LuaOptions, LuaSerdeExt, StdLib, Value, VmState};
use serde::de::DeserializeOwned;

const LUA_MEMORY_LIMIT_BYTES: usize = 16 * 1024 * 1024;
const LUA_HOOK_STEP: u32 = 10_000;
const LUA_MAX_TICKS: usize = 500; // 5,000,000 instructions

thread_local! {
    static ACTIVE_BASE_DIR: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
    static ACTIVE_INCLUDES: RefCell<Option<Rc<RefCell<Vec<PathBuf>>>>> = const { RefCell::new(None) };
}

struct PathContextGuard {
    prev_dir: Option<PathBuf>,
    prev_includes: Option<Rc<RefCell<Vec<PathBuf>>>>,
}

impl PathContextGuard {
    fn enter(base_dir: Option<PathBuf>, includes: Rc<RefCell<Vec<PathBuf>>>) -> Self {
        let prev_dir = ACTIVE_BASE_DIR
            .with(|cell| std::mem::replace(&mut *cell.borrow_mut(), base_dir));
        let prev_includes = ACTIVE_INCLUDES.with(|cell| cell.borrow_mut().replace(includes));
        Self {
            prev_dir,
            prev_includes,
        }
    }
}

impl Drop for PathContextGuard {
    fn drop(&mut self) {
        ACTIVE_BASE_DIR.with(|cell| *cell.borrow_mut() = self.prev_dir.take());
        ACTIVE_INCLUDES.with(|cell| *cell.borrow_mut() = self.prev_includes.take());
    }
}

pub(crate) fn resolve_and_track_path(path: &Path) -> Result<PathBuf, String> {
    let resolved = if let Ok(rest) = path.strip_prefix("~") {
        let home = std::env::home_dir()
            .ok_or_else(|| format!("error retrieving home directory to expand {:?}", path))?;
        home.join(rest)
    } else if path.is_relative() {
        ACTIVE_BASE_DIR.with(|cell| match cell.borrow().as_deref() {
            Some(base) => base.join(path),
            None => path.to_path_buf(),
        })
    } else {
        path.to_path_buf()
    };

    ACTIVE_INCLUDES.with(|cell| {
        if let Some(includes) = cell.borrow().as_ref() {
            let mut list = includes.borrow_mut();
            if !list.contains(&resolved) {
                list.push(resolved.clone());
            }
        }
    });

    Ok(resolved)
}

#[derive(Debug, Clone)]
pub struct LuaConfigError {
    pub message: String,
}

impl LuaConfigError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for LuaConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl Error for LuaConfigError {}
impl Diagnostic for LuaConfigError {}

impl From<mlua::Error> for LuaConfigError {
    fn from(err: mlua::Error) -> Self {
        Self::new(err.to_string())
    }
}

fn resolve_module_path(base_dir: &Path, modname: &str) -> Result<PathBuf, mlua::Error> {
    let trimmed = modname.strip_suffix(".lua").unwrap_or(modname);
    let rel_str = trimmed.replace('.', "/");
    let rel = Path::new(&rel_str);

    if rel.as_os_str().is_empty() {
        return Err(mlua::Error::runtime("require(): empty module name"));
    }

    for comp in rel.components() {
        match comp {
            Component::Normal(_) | Component::CurDir => {}
            _ => {
                return Err(mlua::Error::runtime(format!(
                    "require(\"{modname}\"): path traversal is not allowed"
                )));
            }
        }
    }

    let direct = base_dir.join(format!("{rel_str}.lua"));
    if direct.is_file() {
        return Ok(direct);
    }

    let init = base_dir.join(rel).join("init.lua");
    if init.is_file() {
        return Ok(init);
    }

    Err(mlua::Error::runtime(format!(
        "require(\"{modname}\"): module not found in {}",
        base_dir.display()
    )))
}

/// Evaluates a Lua config chunk in a sandboxed Lua 5.4 VM and deserializes the returned table.
/// Returns the deserialized value alongside all files loaded via `require()` for hot-reloading.
pub fn eval_lua_config<T: DeserializeOwned>(
    path: Option<&Path>,
    text: &str,
) -> (Result<T, LuaConfigError>, Vec<PathBuf>) {
    let includes: Rc<RefCell<Vec<PathBuf>>> = Rc::new(RefCell::new(Vec::new()));
    let res = eval_inner::<T>(path, text, Rc::clone(&includes));
    let tracked = includes.borrow().clone();
    (res, tracked)
}

fn eval_inner<T: DeserializeOwned>(
    path: Option<&Path>,
    text: &str,
    includes: Rc<RefCell<Vec<PathBuf>>>,
) -> Result<T, LuaConfigError> {
    let stdlib = StdLib::TABLE | StdLib::STRING | StdLib::MATH | StdLib::UTF8;
    let lua = Lua::new_with(stdlib, LuaOptions::default())?;
    lua.set_memory_limit(LUA_MEMORY_LIMIT_BYTES)?;

    // Guard against accidental infinite loops freezing compositor startup.
    let ticks = Arc::new(AtomicUsize::new(0));
    lua.set_hook(
        HookTriggers::new().every_nth_instruction(LUA_HOOK_STEP),
        move |_lua, _debug| {
            if ticks.fetch_add(1, Ordering::Relaxed) >= LUA_MAX_TICKS {
                Err(mlua::Error::runtime(
                    "Lua config exceeded instruction limit (possible infinite loop)",
                ))
            } else {
                Ok(VmState::Continue)
            }
        },
    )?;

    // Expose minimal safe `os.getenv` for conditional machine configs.
    let os_table = lua.create_table()?;
    os_table.set(
        "getenv",
        lua.create_function(|_, key: String| Ok(std::env::var(key).ok()))?,
    )?;
    lua.globals().set("os", os_table)?;

    // Expose sandboxed `require()` that records every loaded file for hot-reload.
    let base_dir = path.and_then(|p| p.parent()).map(Path::to_path_buf);
    let loaded = lua.create_table()?;
    let loading: Rc<RefCell<HashSet<PathBuf>>> = Rc::new(RefCell::new(HashSet::new()));
    let includes_ref = Rc::clone(&includes);

    let require_fn = lua.create_function(move |lua, modname: String| -> mlua::Result<Value> {
        let cached: Value = loaded.get(modname.as_str())?;
        if !matches!(cached, Value::Nil) {
            return Ok(cached);
        }

        let Some(dir) = base_dir.as_deref() else {
            return Err(mlua::Error::runtime(
                "require() is unavailable for in-memory configs",
            ));
        };

        let target = resolve_module_path(dir, &modname)?;
        let canonical = std::fs::canonicalize(&target).unwrap_or_else(|_| target.clone());

        if !loading.borrow_mut().insert(canonical.clone()) {
            return Err(mlua::Error::runtime(format!(
                "circular require detected for \"{modname}\""
            )));
        }

        {
            let mut list = includes_ref.borrow_mut();
            if !list.contains(&target) {
                list.push(target.clone());
            }
        }

        let source = std::fs::read_to_string(&target).map_err(|err| {
            loading.borrow_mut().remove(&canonical);
            mlua::Error::runtime(format!("failed to read {}: {err}", target.display()))
        })?;

        let chunk_name = format!("@{}", target.display());
        let eval_res = lua.load(&source).set_name(chunk_name).eval::<Value>();
        loading.borrow_mut().remove(&canonical);

        let val = eval_res?;
        let stored = if matches!(val, Value::Nil) {
            Value::Boolean(true)
        } else {
            val
        };
        loaded.set(modname.as_str(), stored.clone())?;
        Ok(stored)
    })?;
    lua.globals().set("require", require_fn)?;

    let chunk_name = path
        .map(|p| format!("@{}", p.display()))
        .unwrap_or_else(|| "@config.lua".to_string());

    let mut value: Value = lua.load(text).set_name(chunk_name).eval()?;
    if matches!(value, Value::Nil) {
        value = Value::Table(lua.create_table()?);
    }

    let base_dir_for_de = path.and_then(|p| p.parent()).map(Path::to_path_buf);
    let _path_guard = PathContextGuard::enter(base_dir_for_de, Rc::clone(&includes));
    let parsed: T = lua.from_value(value)?;
    Ok(parsed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;
    use std::collections::HashMap;

    #[derive(Debug, Default, PartialEq, Deserialize)]
    #[serde(default, deny_unknown_fields)]
    struct SampleConfig {
        prefer_no_csd: bool,
        gaps: u32,
        binds: HashMap<String, String>,
    }

    #[test]
    fn eval_basic_and_loops() {
        let src = r#"
            local binds = {}
            for i = 1, 3 do
                binds["Mod+" .. i] = "ws_" .. i
            end
            return {
                prefer_no_csd = true,
                gaps = 8,
                binds = binds,
            }
        "#;
        let (res, includes) = eval_lua_config::<SampleConfig>(None, src);
        let cfg = res.unwrap();
        assert!(includes.is_empty());
        assert!(cfg.prefer_no_csd);
        assert_eq!(cfg.gaps, 8);
        assert_eq!(cfg.binds.get("Mod+2").map(String::as_str), Some("ws_2"));
    }

    #[test]
    fn eval_empty_returns_default() {
        let (res, _) = eval_lua_config::<SampleConfig>(None, "-- empty config");
        assert_eq!(res.unwrap(), SampleConfig::default());
    }

    #[test]
    fn guards_infinite_loop() {
        let (res, _) = eval_lua_config::<SampleConfig>(None, "while true do end");
        let err = res.unwrap_err().to_string();
        assert!(err.contains("instruction limit"), "unexpected error: {err}");
    }

    #[test]
    fn require_tracks_includes() {
        let dir = std::env::temp_dir().join(format!("idwt_lua_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let theme = dir.join("theme.lua");
        std::fs::write(&theme, "return { gaps = 12 }").unwrap();
        let main_cfg = dir.join("config.lua");
        let src = r#"
            local t = require("theme")
            return { prefer_no_csd = true, gaps = t.gaps }
        "#;

        let (res, includes) = eval_lua_config::<SampleConfig>(Some(&main_cfg), src);
        let _ = std::fs::remove_dir_all(&dir);

        let cfg = res.unwrap();
        assert_eq!(cfg.gaps, 12);
        assert_eq!(includes, vec![theme]);
    }

    #[test]
    fn batch1_modules_from_lua() {
        use crate::animations::{Animations, AnimationsPart};
        use crate::debug::{Debug as DebugCfg, DebugPart};
        use crate::layout::{Layout, LayoutPart, PresetSize};
        use crate::misc::{Environment, ScreenshotPath};
        use crate::utils::MergeWith;
        use crate::workspace::Workspace;

        let (dbg, _) = eval_lua_config::<DebugPart>(
            None,
            r#"return { preview_render = "screen-capture", render_drm_device = "/dev/dri/renderD128" }"#,
        );
        let dbg = DebugCfg::from_part(&dbg.unwrap());
        assert_eq!(
            dbg.render_drm_device.as_deref(),
            Some(Path::new("/dev/dri/renderD128"))
        );

        let (env, _) = eval_lua_config::<Environment>(
            None,
            r#"return { ELECTRON_OZONE_PLATFORM_HINT = "auto", UNSET_ME = false }"#,
        );
        let env = env.unwrap();
        assert_eq!(env.0.len(), 2);

        let (sp, _) = eval_lua_config::<ScreenshotPath>(None, "return false");
        assert_eq!(sp.unwrap().0, None);

        let (anim, _) = eval_lua_config::<AnimationsPart>(
            None,
            r#"return {
                slowdown = 0.8,
                workspace_switch = false,
                window_open = { duration_ms = 120, curve = "ease-out-cubic" },
            }"#,
        );
        let anim = Animations::from_part(&anim.unwrap());
        assert_eq!(anim.slowdown, 0.8);
        assert!(anim.workspace_switch.0.off);

        let (lay, _) = eval_lua_config::<LayoutPart>(
            None,
            r##"return {
                gaps = 10,
                center_focused_column = "on_overflow",
                default_column_display = "tabbed",
                default_column_width = {},
                preset_column_widths = { { proportion = 0.5 }, { fixed = 1200 } },
                focus_ring = { active_color = "#7fc8ff", active_gradient = { from = "#111", to = "#222", ["in"] = "oklch shorter hue" } },
            }"##,
        );
        let lay = Layout::from_part(&lay.unwrap());
        assert_eq!(lay.gaps, 10.0);
        assert_eq!(lay.default_column_width, None);
        assert_eq!(
            lay.preset_column_widths,
            vec![PresetSize::Proportion(0.5), PresetSize::Fixed(1200)]
        );

        let (ws_bad, _) = eval_lua_config::<Workspace>(
            None,
            r#"return { name = "dev", layout = { insert_hint = { off = true } } }"#,
        );
        assert!(ws_bad.is_err());
    }
}
