use anyhow::Result;
use no_mistakes_core::codebase::rules::manifest_analysis::ClassifiedFinding;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::config::v2::NoMistakesConfig;
pub(crate) use no_mistakes_rules_quality::pnpm_release_age_policy::RULE_ID;
pub(crate) use no_mistakes_rules_quality::pnpm_release_age_policy::{policy, Options};
use std::path::{Path, PathBuf};

pub(crate) mod bunfig;
mod catalogs;
mod dependabot_entry;
mod dependabot_path;
mod effort;
pub(crate) mod included_exclude;
pub(crate) mod inputs;
pub(crate) mod scan;

pub(crate) use effort::diagnostics_with_files_and_sources;

fn rel(root: &Path, path: &Path) -> String {
    relative_slash_path(root, path)
}
