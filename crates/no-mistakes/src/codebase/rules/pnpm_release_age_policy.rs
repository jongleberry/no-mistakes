use super::manifest_analysis::ClassifiedFinding;
use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;

use std::path::{Path, PathBuf};

mod included_exclude;
mod inputs;

mod scan;

pub use no_mistakes_rules_quality::pnpm_release_age_policy::RULE_ID;
pub(crate) use no_mistakes_rules_quality::pnpm_release_age_policy::{policy, Options};
super::borrowed_source_rule_entrypoints!();
mod effort;
pub(crate) use effort::check_with_files_sources_and_deferred_suppression;
pub use effort::diagnostics_with_files_and_sources;

fn rel(root: &Path, path: &Path) -> String {
    relative_slash_path(root, path)
}

#[cfg(test)]
mod scan_edges;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests_include;
