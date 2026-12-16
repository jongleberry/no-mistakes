use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
pub use no_mistakes_rules_quality::structured_config_policy::RULE_ID;
pub(crate) use no_mistakes_rules_quality::structured_config_policy::{scan, Options};
use std::path::{Path, PathBuf};

mod execution;
#[doc(hidden)]
pub use execution::diagnostics_with_files_and_sources;
super::diagnostic_source_rule_entrypoints!();
