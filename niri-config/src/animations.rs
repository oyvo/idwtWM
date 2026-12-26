use std::fs;
use std::path::PathBuf;

use serde::de;
use serde::{Deserialize, Deserializer};


use crate::utils::MergeWith;
use crate::FloatOrInt;

#[derive(Debug, Clone, PartialEq)]
pub struct Animations {
    pub off: bool,
    pub slowdown: f64,
    pub workspace_switch: WorkspaceSwitchAnim,
    pub window_open: WindowOpenAnim,
    pub window_close: WindowCloseAnim,
    pub horizontal_view_movement: HorizontalViewMovementAnim,
    pub window_movement: WindowMovementAnim,
    pub window_resize: WindowResizeAnim,
    pub config_notification_open_close: ConfigNotificationOpenCloseAnim,
    pub exit_confirmation_open_close: ExitConfirmationOpenCloseAnim,
    pub screenshot_ui_open: ScreenshotUiOpenAnim,
    pub overview_open_close: OverviewOpenCloseAnim,
    pub recent_windows_close: RecentWindowsCloseAnim,
}

impl Default for Animations {
    fn default() -> Self {
        Self {
            off: false,
            slowdown: 1.,
            workspace_switch: Default::default(),
            horizontal_view_movement: Default::default(),
            window_movement: Default::default(),
            window_open: Default::default(),
            window_close: Default::default(),
            window_resize: Default::default(),
            config_notification_open_close: Default::default(),
            exit_confirmation_open_close: Default::default(),
            screenshot_ui_open: Default::default(),
            overview_open_close: Default::default(),
            recent_windows_close: Default::default(),
        }
    }
}

#[derive(Deserialize, Debug, Default, Clone, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct AnimationsPart {
    pub off: bool,
    pub on: bool,
    pub slowdown: Option<FloatOrInt<0, { i32::MAX }>>,
    pub workspace_switch: Option<WorkspaceSwitchAnim>,
    pub window_open: Option<WindowOpenAnim>,
    pub window_close: Option<WindowCloseAnim>,
    pub horizontal_view_movement: Option<HorizontalViewMovementAnim>,
    pub window_movement: Option<WindowMovementAnim>,
    pub window_resize: Option<WindowResizeAnim>,
    pub config_notification_open_close: Option<ConfigNotificationOpenCloseAnim>,
    pub exit_confirmation_open_close: Option<ExitConfirmationOpenCloseAnim>,
    pub screenshot_ui_open: Option<ScreenshotUiOpenAnim>,
    pub overview_open_close: Option<OverviewOpenCloseAnim>,
    pub recent_windows_close: Option<RecentWindowsCloseAnim>,
}

impl MergeWith<AnimationsPart> for Animations {
    fn merge_with(&mut self, part: &AnimationsPart) {
        self.off |= part.off;
        if part.on {
            self.off = false;
        }

        merge!((self, part), slowdown);

        // Animation properties are fairly tied together, except maybe `off`. So let's just save
        // ourselves the work and not merge within individual animations.
        merge_clone!(
            (self, part),
            workspace_switch,
            window_open,
            window_close,
            horizontal_view_movement,
            window_movement,
            window_resize,
            config_notification_open_close,
            exit_confirmation_open_close,
            screenshot_ui_open,
            overview_open_close,
            recent_windows_close,
        );
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Animation {
    pub off: bool,
    pub kind: Kind,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Easing(EasingParams),
    Spring(SpringParams),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EasingParams {
    pub duration_ms: u32,
    pub curve: Curve,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Curve {
    Linear,
    EaseOutQuad,
    EaseOutCubic,
    EaseOutExpo,
    CubicBezier(f64, f64, f64, f64),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringParams {
    pub damping_ratio: f64,
    pub stiffness: u32,
    pub epsilon: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorkspaceSwitchAnim(pub Animation);

impl Default for WorkspaceSwitchAnim {
    fn default() -> Self {
        Self(Animation {
            off: false,
            kind: Kind::Spring(SpringParams {
                damping_ratio: 1.,
                stiffness: 1000,
                epsilon: 0.0001,
            }),
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WindowOpenAnim {
    pub anim: Animation,
    pub custom_shader: Option<String>,
}

impl Default for WindowOpenAnim {
    fn default() -> Self {
        Self {
            anim: Animation {
                off: false,
                kind: Kind::Easing(EasingParams {
                    duration_ms: 150,
                    curve: Curve::EaseOutExpo,
                }),
            },
            custom_shader: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WindowCloseAnim {
    pub anim: Animation,
    pub custom_shader: Option<String>,
}

impl Default for WindowCloseAnim {
    fn default() -> Self {
        Self {
            anim: Animation {
                off: false,
                kind: Kind::Easing(EasingParams {
                    duration_ms: 150,
                    curve: Curve::EaseOutQuad,
                }),
            },
            custom_shader: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HorizontalViewMovementAnim(pub Animation);

impl Default for HorizontalViewMovementAnim {
    fn default() -> Self {
        Self(Animation {
            off: false,
            kind: Kind::Spring(SpringParams {
                damping_ratio: 1.,
                stiffness: 800,
                epsilon: 0.0001,
            }),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowMovementAnim(pub Animation);

impl Default for WindowMovementAnim {
    fn default() -> Self {
        Self(Animation {
            off: false,
            kind: Kind::Spring(SpringParams {
                damping_ratio: 1.,
                stiffness: 800,
                epsilon: 0.0001,
            }),
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WindowResizeAnim {
    pub anim: Animation,
    pub custom_shader: Option<String>,
}

impl Default for WindowResizeAnim {
    fn default() -> Self {
        Self {
            anim: Animation {
                off: false,
                kind: Kind::Spring(SpringParams {
                    damping_ratio: 1.,
                    stiffness: 800,
                    epsilon: 0.0001,
                }),
            },
            custom_shader: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConfigNotificationOpenCloseAnim(pub Animation);

impl Default for ConfigNotificationOpenCloseAnim {
    fn default() -> Self {
        Self(Animation {
            off: false,
            kind: Kind::Spring(SpringParams {
                damping_ratio: 0.6,
                stiffness: 1000,
                epsilon: 0.001,
            }),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExitConfirmationOpenCloseAnim(pub Animation);

impl Default for ExitConfirmationOpenCloseAnim {
    fn default() -> Self {
        Self(Animation {
            off: false,
            kind: Kind::Spring(SpringParams {
                damping_ratio: 0.6,
                stiffness: 500,
                epsilon: 0.01,
            }),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScreenshotUiOpenAnim(pub Animation);

impl Default for ScreenshotUiOpenAnim {
    fn default() -> Self {
        Self(Animation {
            off: false,
            kind: Kind::Easing(EasingParams {
                duration_ms: 200,
                curve: Curve::EaseOutQuad,
            }),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OverviewOpenCloseAnim(pub Animation);

impl Default for OverviewOpenCloseAnim {
    fn default() -> Self {
        Self(Animation {
            off: false,
            kind: Kind::Spring(SpringParams {
                damping_ratio: 1.,
                stiffness: 800,
                epsilon: 0.0001,
            }),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RecentWindowsCloseAnim(pub Animation);

impl Default for RecentWindowsCloseAnim {
    fn default() -> Self {
        Self(Animation {
            off: false,
            kind: Kind::Spring(SpringParams {
                damping_ratio: 1.,
                stiffness: 800,
                epsilon: 0.001,
            }),
        })
    }
}

impl Animation {
    pub fn new_off() -> Self {
        Self {
            off: true,
            kind: Kind::Easing(EasingParams {
                duration_ms: 0,
                curve: Curve::Linear,
            }),
        }
    }

}

impl<'de> Deserialize<'de> for SpringParams {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct SpringRaw {
            damping_ratio: f64,
            stiffness: u32,
            epsilon: f64,
        }

        let raw = SpringRaw::deserialize(deserializer)?;
        if !(0.1..=10.).contains(&raw.damping_ratio) {
            return Err(de::Error::custom(
                "damping_ratio must be between 0.1 and 10.0",
            ));
        }
        if raw.stiffness < 1 {
            return Err(de::Error::custom("stiffness must be >= 1"));
        }
        if !(0.00001..=0.1).contains(&raw.epsilon) {
            return Err(de::Error::custom(
                "epsilon must be between 0.00001 and 0.1",
            ));
        }

        Ok(Self {
            damping_ratio: raw.damping_ratio,
            stiffness: raw.stiffness,
            epsilon: raw.epsilon,
        })
    }
}

impl<'de> Deserialize<'de> for Curve {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct CubicBezierTable {
            cubic_bezier: [f64; 4],
        }

        #[derive(Deserialize)]
        #[serde(untagged)]
        enum CurveDe {
            Named(String),
            BezierArray([f64; 4]),
            BezierTable(CubicBezierTable),
        }

        let validate_bezier = |[x1, y1, x2, y2]: [f64; 4]| -> Result<Curve, D::Error> {
            if !(0.0..=1.0).contains(&x1) {
                return Err(de::Error::custom(
                    "cubic_bezier x1 must be between 0 and 1",
                ));
            }
            if !(0.0..=1.0).contains(&x2) {
                return Err(de::Error::custom(
                    "cubic_bezier x2 must be between 0 and 1",
                ));
            }
            Ok(Curve::CubicBezier(x1, y1, x2, y2))
        };

        match CurveDe::deserialize(deserializer)? {
            CurveDe::Named(name) => match name.as_str() {
                "linear" => Ok(Curve::Linear),
                "ease-out-quad" | "ease_out_quad" => Ok(Curve::EaseOutQuad),
                "ease-out-cubic" | "ease_out_cubic" => Ok(Curve::EaseOutCubic),
                "ease-out-expo" | "ease_out_expo" => Ok(Curve::EaseOutExpo),
                other => Err(de::Error::custom(format!(
                    "unexpected animation curve `{other}`; expected linear, ease-out-quad, ease-out-cubic, ease-out-expo, or cubic_bezier"
                ))),
            },
            CurveDe::BezierArray(pts) => validate_bezier(pts),
            CurveDe::BezierTable(t) => validate_bezier(t.cubic_bezier),
        }
    }
}

impl Animation {
    fn deserialize_with_default<'de, D: Deserializer<'de>>(
        deserializer: D,
        default: Self,
        allow_custom_shader: bool,
    ) -> Result<(Self, Option<String>), D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct ShaderPath {
            path: PathBuf,
        }

        #[derive(Deserialize)]
        #[serde(untagged)]
        enum CustomShaderDe {
            Inline(String),
            Path(ShaderPath),
        }

        #[derive(Default, Deserialize)]
        #[serde(default, deny_unknown_fields)]
        struct AnimTable {
            off: bool,
            spring: Option<SpringParams>,
            duration_ms: Option<u32>,
            curve: Option<Curve>,
            custom_shader: Option<CustomShaderDe>,
        }

        #[derive(Deserialize)]
        #[serde(untagged)]
        enum AnimDe {
            Enabled(bool),
            Table(AnimTable),
        }

        let table = match AnimDe::deserialize(deserializer)? {
            AnimDe::Enabled(enabled) => {
                return Ok((
                    Self {
                        off: !enabled,
                        kind: default.kind,
                    },
                    None,
                ));
            }
            AnimDe::Table(t) => t,
        };

        if !allow_custom_shader && table.custom_shader.is_some() {
            return Err(de::Error::custom(
                "custom_shader is not supported for this animation",
            ));
        }

        let has_easing = table.duration_ms.is_some() || table.curve.is_some();
        if table.spring.is_some() && has_easing {
            return Err(de::Error::custom(
                "cannot set both spring and easing parameters at once",
            ));
        }

        let custom_shader = match table.custom_shader {
            None => None,
            Some(CustomShaderDe::Inline(src)) => Some(src),
            Some(CustomShaderDe::Path(ShaderPath { path })) => {
                let resolved = crate::lua::resolve_and_track_path(&path)
                    .map_err(de::Error::custom)?;
                let text = fs::read_to_string(&resolved).map_err(|err| {
                    de::Error::custom(format!(
                        "failed to read custom shader from {resolved:?}: {err}"
                    ))
                })?;
                Some(text)
            }
        };

        let kind = if let Some(spring) = table.spring {
            Kind::Spring(spring)
        } else if !has_easing {
            default.kind
        } else {
            let fallback = match default.kind {
                Kind::Easing(e) => e,
                Kind::Spring(_) => EasingParams {
                    duration_ms: 250,
                    curve: Curve::EaseOutCubic,
                },
            };
            Kind::Easing(EasingParams {
                duration_ms: table.duration_ms.unwrap_or(fallback.duration_ms),
                curve: table.curve.unwrap_or(fallback.curve),
            })
        };

        Ok((Self { off: table.off, kind }, custom_shader))
    }
}

macro_rules! impl_simple_anim_deserialize {
    ($($ty:ident),+ $(,)?) => {
        $(
            impl<'de> Deserialize<'de> for $ty {
                fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                    let (anim, _) = Animation::deserialize_with_default(
                        deserializer,
                        Self::default().0,
                        false,
                    )?;
                    Ok(Self(anim))
                }
            }
        )+
    };
}

macro_rules! impl_shader_anim_deserialize {
    ($($ty:ident),+ $(,)?) => {
        $(
            impl<'de> Deserialize<'de> for $ty {
                fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                    let (anim, custom_shader) = Animation::deserialize_with_default(
                        deserializer,
                        Self::default().anim,
                        true,
                    )?;
                    Ok(Self { anim, custom_shader })
                }
            }
        )+
    };
}

impl_simple_anim_deserialize!(
    WorkspaceSwitchAnim,
    HorizontalViewMovementAnim,
    WindowMovementAnim,
    ConfigNotificationOpenCloseAnim,
    ExitConfirmationOpenCloseAnim,
    ScreenshotUiOpenAnim,
    OverviewOpenCloseAnim,
    RecentWindowsCloseAnim,
);

impl_shader_anim_deserialize!(WindowOpenAnim, WindowCloseAnim, WindowResizeAnim);
