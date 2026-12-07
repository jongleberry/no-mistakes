mod composites;
mod diagnostics;
mod workflow;

pub(in crate::codebase::rules) use no_mistakes_rules_actions::workflow_script_paths::options;
pub const RULE_ID: &str = no_mistakes_rules_actions::workflow_script_paths::RULE_ID;

pub use diagnostics::{check, diagnostics_with_files_and_sources};
pub(crate) use diagnostics::{check_with_files, check_with_files_sources_and_deferred_suppression};

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
