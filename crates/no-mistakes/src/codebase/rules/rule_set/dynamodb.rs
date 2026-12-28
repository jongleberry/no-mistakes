//! Thin DynamoDB rules, API, and CLI handler registered above `no-mistakes-core`.

use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::any::Any;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

pub type DynamodbScans = Arc<BTreeMap<PathBuf, Vec<Vec<String>>>>;
pub type DynamodbExtractTsProgram = for<'a> fn(
    &str,
    &oxc_ast::ast::Program<'a>,
    &str,
    &[Vec<String>],
    Arc<crate::fx::FxHashMap<u32, u32>>,
) -> Box<dyn Any + Send + Sync>;
pub type DynamodbSafetyPrepared = fn(
    &Path,
    &NoMistakesConfig,
    &[PathBuf],
    Option<&CheckFactMap>,
    &SourceStore,
    Option<&AnalysisSession>,
    bool,
) -> Result<AnalysisDiagnostics>;
pub type DynamodbBudgetsPrepared = fn(
    &Path,
    &NoMistakesConfig,
    &[PathBuf],
    &SourceStore,
    Option<&AnalysisSession>,
    bool,
) -> Result<AnalysisDiagnostics>;

pub struct DynamodbRules {
    pub validate_safety_options: fn(&RuleDef) -> Result<()>,
    pub validate_budgets_options: fn(&RuleDef) -> Result<()>,
    pub budgets_explicit_inputs: fn(&Path, &RuleDef) -> Result<Vec<PathBuf>>,
    pub required_scans:
        fn(&Path, &NoMistakesConfig, &[PathBuf], &SourceStore) -> Result<DynamodbScans>,
    pub extract_ts_program: DynamodbExtractTsProgram,
    pub safety_check_with_files:
        fn(&Path, &NoMistakesConfig, &[PathBuf]) -> Result<Vec<RuleFinding>>,
    pub safety_diagnostics_prepared: DynamodbSafetyPrepared,
    pub budgets_check_with_files:
        fn(&Path, &NoMistakesConfig, &[PathBuf]) -> Result<Vec<RuleFinding>>,
    pub budgets_diagnostics_prepared: DynamodbBudgetsPrepared,
    pub run_cli: fn(crate::dynamodb::DynamodbArgs) -> Result<ExitCode>,
}
