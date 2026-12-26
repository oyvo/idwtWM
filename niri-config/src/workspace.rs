use serde::de;
use serde::{Deserialize, Deserializer};

use crate::LayoutPart;

fn deserialize_string_or_vec<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum OneOrMany {
        One(String),
        Many(Vec<String>),
    }

    match OneOrMany::deserialize(deserializer)? {
        OneOrMany::One(s) => Ok(vec![s]),
        OneOrMany::Many(v) => Ok(v),
    }
}

#[derive(Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Workspace {
    pub name: WorkspaceName,
    #[serde(default, deserialize_with = "deserialize_string_or_vec")]
    pub open_on_output: Vec<String>,
    #[serde(default)]
    pub layout: Option<WorkspaceLayoutPart>,
}

#[derive(Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(transparent)]
pub struct WorkspaceName(pub String);

#[derive(Debug, Clone, PartialEq)]
pub struct WorkspaceLayoutPart(pub LayoutPart);

impl<'de> Deserialize<'de> for WorkspaceLayoutPart {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let layout = LayoutPart::deserialize(deserializer)?;
        if layout.empty_workspace_above_first.is_some() {
            return Err(de::Error::custom(
                "`empty_workspace_above_first` is not allowed inside `workspace.layout`",
            ));
        }
        if layout.insert_hint.is_some() {
            return Err(de::Error::custom(
                "`insert_hint` is not allowed inside `workspace.layout`",
            ));
        }
        Ok(Self(layout))
    }
}
