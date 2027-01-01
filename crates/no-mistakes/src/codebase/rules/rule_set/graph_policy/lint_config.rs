//! Lint suppression, lint enforcement, ast-grep freshness, and config rules above `no-mistakes-core`.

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

mod fallback;
pub(super) use fallback::CORE_FALLBACK;

#[cfg(test)]
mod tests;

pub type ForbiddenLintCollectOpaque =
    fn(&oxc_ast::ast::Program<'_>, &str) -> Box<dyn Any + Send + Sync>;

pub type ForbiddenLintCollectNonTsOpaque =
    fn(&AnalysisSession, &Path, &str, bool) -> (Box<dyn Any + Send + Sync>, Option<String>);

pub type ForbiddenLintScopeFiles =
    fn(&Path, &NoMistakesConfig, &[PathBuf]) -> Result<Arc<BTreeSet<PathBuf>>>;

pub type ForbiddenLintApplicationHasFiles =
    fn(&Path, &NoMistakesConfig, &RuleDef, &[PathBuf], &mut InferredRoots) -> Result<bool>;

pub type ForbiddenLintCheckPrepared = fn(
    &Path,
    &NoMistakesConfig,
    &[PathBuf],
    &SourceStore,
    Option<&CheckFactMap>,
    bool,
) -> Result<Vec<RuleFinding>>;

pub type LintEnforcementCoveredFiles = fn(
    &Path,
    &NoMistakesConfig,
    &[PathBuf],
    &str,
    Option<&CheckFactMap>,
    &SourceStore,
) -> Result<BTreeSet<PathBuf>>;

pub type LintEnforcementCheckPrepared = fn(
    &Path,
    &NoMistakesConfig,
    &[PathBuf],
    &SourceStore,
    Option<&CheckFactMap>,
) -> Result<Vec<RuleFinding>>;

pub type FilesRuleCheck = fn(&Path, &NoMistakesConfig, &[PathBuf]) -> Result<Vec<RuleFinding>>;

pub type SourcedRuleCheck =
    fn(&Path, &NoMistakesConfig, &[PathBuf], &SourceStore) -> Result<Vec<RuleFinding>>;

pub struct LintConfigRules {
    pub forbidden_lint_validate: fn(&RuleDef) -> Result<()>,
    pub forbidden_lint_collect_opaque: ForbiddenLintCollectOpaque,
    pub forbidden_lint_collect_non_ts_opaque: ForbiddenLintCollectNonTsOpaque,
    pub forbidden_lint_required_files: ForbiddenLintScopeFiles,
    pub forbidden_lint_attribute_paths: ForbiddenLintScopeFiles,
    pub forbidden_lint_application_has_files: ForbiddenLintApplicationHasFiles,
    pub forbidden_lint_check_with_files: FilesRuleCheck,
    pub forbidden_lint_check_prepared: ForbiddenLintCheckPrepared,
    pub lint_enforcement_validate: fn(&RuleDef) -> Result<()>,
    pub lint_enforcement_required_files:
        fn(&Path, &NoMistakesConfig, &[PathBuf]) -> Result<BTreeSet<PathBuf>>,
    pub lint_enforcement_covered_files: LintEnforcementCoveredFiles,
    pub lint_enforcement_coalesce: fn(&mut Vec<RuleFinding>),
    pub lint_enforcement_check_with_files: FilesRuleCheck,
    pub lint_enforcement_check_prepared: LintEnforcementCheckPrepared,
    pub ast_grep_validate: fn(&RuleDef) -> Result<()>,
    pub ast_grep_check: SourcedRuleCheck,
    pub no_mistakes_config_validate: fn(&RuleDef) -> Result<()>,
    pub no_mistakes_config_check: SourcedRuleCheck,
}
