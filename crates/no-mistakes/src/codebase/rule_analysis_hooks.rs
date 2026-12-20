use crate::codebase::check_facts::CheckFactPlan;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use oxc_ast::ast::Program;
use std::any::Any;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

type PrepareRequestedRuleConfig = fn(
    &Path,
    &str,
    &NoMistakesConfig,
    &[PathBuf],
    &SourceStore,
) -> Result<Option<NoMistakesConfig>>;
type CollectCspAllowedOrigins =
    fn(&Path, &str, &Program<'_>, &CheckFactPlan) -> Option<Box<dyn Any + Send + Sync>>;
type CollectLintSuppressions = fn(&Program<'_>, &str) -> Box<dyn Any + Send + Sync>;
type CollectNonTsLintSuppressions = fn(&Path, &str) -> (Box<dyn Any + Send + Sync>, Option<String>);
type LintSuppressionRequiredFiles =
    fn(&Path, &NoMistakesConfig, &[PathBuf]) -> Result<Arc<BTreeSet<PathBuf>>>;

pub(crate) struct Hooks {
    pub(crate) prepare_requested_rule_config: PrepareRequestedRuleConfig,
    pub(crate) collect_csp_allowed_origins: CollectCspAllowedOrigins,
    pub(crate) collect_lint_suppressions: CollectLintSuppressions,
    pub(crate) collect_non_ts_lint_suppressions: CollectNonTsLintSuppressions,
    pub(crate) lint_suppression_required_files: LintSuppressionRequiredFiles,
}

static HOOKS: OnceLock<&'static Hooks> = OnceLock::new();

pub(crate) fn register(hooks: &'static Hooks) {
    HOOKS.get_or_init(|| hooks);
}

fn hooks() -> &'static Hooks {
    HOOKS
        .get()
        .expect("rule analysis hooks registered by the facade")
}

pub(crate) fn prepare_requested_rule_config(
    root: &Path,
    rule_id: &str,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Option<NoMistakesConfig>> {
    (hooks().prepare_requested_rule_config)(root, rule_id, config, files, sources)
}

pub(crate) fn collect_csp_allowed_origins(
    path: &Path,
    source: &str,
    program: &Program<'_>,
    plan: &CheckFactPlan,
) -> Option<Box<dyn Any + Send + Sync>> {
    (hooks().collect_csp_allowed_origins)(path, source, program, plan)
}

pub(crate) fn collect_lint_suppressions(
    program: &Program<'_>,
    source: &str,
) -> Box<dyn Any + Send + Sync> {
    (hooks().collect_lint_suppressions)(program, source)
}

pub(crate) fn collect_non_ts_lint_suppressions(
    path: &Path,
    source: &str,
) -> (Box<dyn Any + Send + Sync>, Option<String>) {
    (hooks().collect_non_ts_lint_suppressions)(path, source)
}

pub(crate) fn lint_suppression_required_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Arc<BTreeSet<PathBuf>>> {
    (hooks().lint_suppression_required_files)(root, config, files)
}
