//! Fallback stubs used only when `no-mistakes-core` library tests run without the facade.

use super::LintConfigRules;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::config::InferredRoots;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::any::Any;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn noop_validate(_: &RuleDef) -> Result<()> {
    Ok(())
}

fn noop_collect_opaque(_: &oxc_ast::ast::Program<'_>, _: &str) -> Box<dyn Any + Send + Sync> {
    Box::new(())
}

fn noop_collect_non_ts_opaque(
    _: &AnalysisSession,
    _: &Path,
    _: &str,
    _: bool,
) -> (Box<dyn Any + Send + Sync>, Option<String>) {
    (Box::new(()), None)
}

fn noop_arc_paths(_: &Path, _: &NoMistakesConfig, _: &[PathBuf]) -> Result<Arc<BTreeSet<PathBuf>>> {
    Ok(Arc::new(BTreeSet::new()))
}

fn noop_paths(_: &Path, _: &NoMistakesConfig, _: &[PathBuf]) -> Result<BTreeSet<PathBuf>> {
    Ok(BTreeSet::new())
}

fn noop_covered_files(
    _: &Path,
    _: &NoMistakesConfig,
    _: &[PathBuf],
    _: &str,
    _: Option<&CheckFactMap>,
    _: &SourceStore,
) -> Result<BTreeSet<PathBuf>> {
    Ok(BTreeSet::new())
}

fn noop_coalesce(_: &mut Vec<RuleFinding>) {}

fn noop_application_has_files(
    _: &Path,
    _: &NoMistakesConfig,
    _: &RuleDef,
    _: &[PathBuf],
    _: &mut InferredRoots,
) -> Result<bool> {
    Ok(false)
}

fn noop_files_check(_: &Path, _: &NoMistakesConfig, _: &[PathBuf]) -> Result<Vec<RuleFinding>> {
    Ok(Vec::new())
}

fn noop_sourced_check(
    _: &Path,
    _: &NoMistakesConfig,
    _: &[PathBuf],
    _: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    Ok(Vec::new())
}

fn noop_forbidden_prepared(
    _: &Path,
    _: &NoMistakesConfig,
    _: &[PathBuf],
    _: &SourceStore,
    _: Option<&CheckFactMap>,
    _: bool,
) -> Result<Vec<RuleFinding>> {
    Ok(Vec::new())
}

fn noop_enforcement_prepared(
    _: &Path,
    _: &NoMistakesConfig,
    _: &[PathBuf],
    _: &SourceStore,
    _: Option<&CheckFactMap>,
) -> Result<Vec<RuleFinding>> {
    Ok(Vec::new())
}

pub(in crate::codebase::rules::rule_set::graph_policy) const CORE_FALLBACK: LintConfigRules =
    LintConfigRules {
        forbidden_lint_validate: noop_validate,
        forbidden_lint_collect_opaque: noop_collect_opaque,
        forbidden_lint_collect_non_ts_opaque: noop_collect_non_ts_opaque,
        forbidden_lint_required_files: noop_arc_paths,
        forbidden_lint_attribute_paths: noop_arc_paths,
        forbidden_lint_application_has_files: noop_application_has_files,
        forbidden_lint_check_with_files: noop_files_check,
        forbidden_lint_check_prepared: noop_forbidden_prepared,
        lint_enforcement_validate: noop_validate,
        lint_enforcement_required_files: noop_paths,
        lint_enforcement_covered_files: noop_covered_files,
        lint_enforcement_coalesce: noop_coalesce,
        lint_enforcement_check_with_files: noop_files_check,
        lint_enforcement_check_prepared: noop_enforcement_prepared,
        ast_grep_validate: noop_validate,
        ast_grep_check: noop_sourced_check,
        no_mistakes_config_validate: noop_validate,
        no_mistakes_config_check: noop_sourced_check,
    };
