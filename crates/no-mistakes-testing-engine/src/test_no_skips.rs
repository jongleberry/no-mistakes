use serde::Deserialize;
use std::path::Path;

mod rust;
mod rust_aliases;
mod rust_aliases_resolve;
mod rust_cfg;
mod rust_children;
mod rust_contexts;
mod rust_glob_targets;
mod rust_mod_files;
mod rust_mod_paths;

pub use rust::{
    parse_file_facts as parse_rust_file_facts, visit_skips, RustFileFacts, RustSkipDetail,
};
pub use rust_contexts::RustModuleContexts;
pub use rust_mod_files::{RustModuleFactsLoader, RustModuleLoadError, RustModuleLoadOutcome};
pub use rust_mod_paths::RustModuleRootKind;

pub fn is_native_source(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|ext| ext.to_str()),
        Some("rs" | "cs" | "swift" | "go" | "py" | "php" | "rb" | "java" | "kt" | "kts")
    )
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Options {
    #[serde(deserialize_with = "crate::test_no_skips::python_bases")]
    pub python_test_bases: Vec<String>,
    pub allow: Vec<AllowKind>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AllowKind {
    Ignore,
    Skip,
    Conditional,
    Disabled,
}

impl AllowKind {
    pub fn target(self) -> &'static str {
        match self {
            Self::Ignore => "ignore",
            Self::Skip => "skip",
            Self::Conditional => "conditional",
            Self::Disabled => "disabled",
        }
    }
}

pub(crate) fn python_bases<'de, D: serde::Deserializer<'de>>(
    input: D,
) -> Result<Vec<String>, D::Error> {
    let paths = Vec::<String>::deserialize(input)?;
    for path in &paths {
        if !path.contains('.')
            || !path.split('.').all(|part| {
                let mut chars = part.chars();
                chars.next().is_some_and(|c| c == '_' || c.is_alphabetic())
                    && chars.all(|c| c == '_' || c.is_alphanumeric())
            })
        {
            return Err(serde::de::Error::custom(format!(
                "pythonTestBases expects qualified Python class names like framework.tests.Base, got {path:?}"
            )));
        }
    }
    Ok(paths)
}
