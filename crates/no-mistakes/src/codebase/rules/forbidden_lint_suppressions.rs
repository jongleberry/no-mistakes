use crate::codebase::{
    analysis_session::AnalysisSession, check_facts::CheckFactMap, ts_source::SourceStore,
};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::any::Any;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const RULE_ID: &str = "forbidden-lint-suppressions";

pub(crate) mod attribute_paths {
    use super::{NoMistakesConfig, Path, PathBuf, Result};
    use std::collections::BTreeSet;
    use std::sync::Arc;

    pub(crate) fn selected(
        root: &Path,
        config: &NoMistakesConfig,
        files: &[PathBuf],
    ) -> Result<Arc<BTreeSet<PathBuf>>> {
        (super::super::rule_set::graph_policy()
            .lint_config
            .forbidden_lint_attribute_paths)(root, config, files)
    }
}

pub(crate) fn validate_rule(rule: &RuleDef) -> Result<()> {
    (super::rule_set::graph_policy()
        .lint_config
        .forbidden_lint_validate)(rule)
}

pub(crate) fn collect_opaque(
    program: &oxc_ast::ast::Program<'_>,
    source: &str,
) -> Box<dyn Any + Send + Sync> {
    (super::rule_set::graph_policy()
        .lint_config
        .forbidden_lint_collect_opaque)(program, source)
}

pub(crate) fn collect_non_ts_opaque(
    session: &AnalysisSession,
    path: &Path,
    source: &str,
    attributes: bool,
) -> (Box<dyn Any + Send + Sync>, Option<String>) {
    (super::rule_set::graph_policy()
        .lint_config
        .forbidden_lint_collect_non_ts_opaque)(session, path, source, attributes)
}

/// Exact configured scope, shared by fact preparation and finding projection.
#[doc(hidden)]
pub fn required_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Arc<BTreeSet<PathBuf>>> {
    (super::rule_set::graph_policy()
        .lint_config
        .forbidden_lint_required_files)(root, config, files)
}

pub(super) fn application_has_files_with_inferred(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    files: &[PathBuf],
    inferred: &mut crate::codebase::config::InferredRoots,
) -> Result<bool> {
    (super::rule_set::graph_policy()
        .lint_config
        .forbidden_lint_application_has_files)(root, config, rule, files, inferred)
}

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    (super::rule_set::graph_policy()
        .lint_config
        .forbidden_lint_check_with_files)(root, config, files)
}

pub(crate) fn check_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    facts: Option<&CheckFactMap>,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    (super::rule_set::graph_policy()
        .lint_config
        .forbidden_lint_check_prepared)(root, config, files, sources, facts, defer_suppression)
}
