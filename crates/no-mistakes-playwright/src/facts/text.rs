use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum AppTextKind {
    VisibleText,
    Label,
    Placeholder,
    Alt,
    Title,
    AccessibleName,
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct AppTextTarget {
    pub file: PathBuf,
    pub app_file: Arc<String>,
    pub kind: AppTextKind,
    pub role: Option<String>,
    pub text: String,
    pub hidden: bool,
    pub selector_refs: Vec<SelectorRef>,
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum LocatorKind {
    Role,
    Text,
    Label,
    Placeholder,
    Alt,
    Title,
}

impl LocatorKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Role => "role",
            Self::Text => "text",
            Self::Label => "label",
            Self::Placeholder => "placeholder",
            Self::Alt => "alt",
            Self::Title => "title",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct PlaywrightTextLocator {
    pub kind: LocatorKind,
    pub role: Option<String>,
    pub text: String,
    pub locator: String,
    pub exact: bool,
    pub include_hidden: bool,
}

pub fn normalize_locator_text(value: &str) -> Option<String> {
    let normalized = value.split_whitespace().collect::<Vec<_>>().join(" ");
    (!normalized.is_empty()).then_some(normalized)
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectorRef {
    pub attribute: String,
    pub value: String,
}
