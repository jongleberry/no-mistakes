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
