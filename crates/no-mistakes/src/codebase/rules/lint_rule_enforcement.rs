use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "lint-rule-enforcement";

pub(crate) fn validate_rule(rule: &RuleDef) -> Result<()> {
    (super::rule_set::graph_policy()
        .lint_config
        .lint_enforcement_validate)(rule)
}

pub(crate) fn required_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<BTreeSet<PathBuf>> {
    (super::rule_set::graph_policy()
        .lint_config
        .lint_enforcement_required_files)(root, config, files)
}

pub(super) fn covered_files(
    root: &Path,
    settings: &NoMistakesConfig,
    files: &[PathBuf],
    id: &str,
    facts: Option<&CheckFactMap>,
    sources: &SourceStore,
) -> Result<BTreeSet<PathBuf>> {
    (super::rule_set::graph_policy()
        .lint_config
        .lint_enforcement_covered_files)(root, settings, files, id, facts, sources)
}

#[doc(hidden)]
pub fn coalesce(findings: &mut Vec<RuleFinding>) {
    (super::rule_set::graph_policy()
        .lint_config
        .lint_enforcement_coalesce)(findings);
}

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    (super::rule_set::graph_policy()
        .lint_config
        .lint_enforcement_check_with_files)(root, config, files)
}

pub(crate) fn check_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    facts: Option<&CheckFactMap>,
) -> Result<Vec<RuleFinding>> {
    (super::rule_set::graph_policy()
        .lint_config
        .lint_enforcement_check_prepared)(root, config, files, sources, facts)
}
