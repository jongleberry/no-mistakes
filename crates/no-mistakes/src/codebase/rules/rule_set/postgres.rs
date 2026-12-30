//! PostgreSQL rule evaluators and hooks registered above `no-mistakes-core`.

use super::super::host::GraphRuleRequest;
use super::super::validate_options::ValidationContext;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::graph::PreparedGraphConfig;
use crate::codebase::postgres::{EmbeddedSqlOptions, SqlStatementFileFacts};
use crate::codebase::ts_resolver::WorkspaceFallbackResolver;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_postgres_engine::lock_inventory::LockInventoryReport;
use no_mistakes_postgres_engine::{SchemaCatalog, SchemaProvenance};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::any::Any;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

pub type PostgresValidateRule =
    fn(&RuleDef, &ValidationContext<'_>) -> Option<Result<BTreeSet<String>>>;

pub struct PostgresFilesystemRequest<'a> {
    pub rule_id: &'a str,
    pub root: &'a Path,
    pub config: &'a NoMistakesConfig,
    pub files: &'a [PathBuf],
    pub sources: &'a Arc<SourceStore>,
    pub facts: Option<&'a CheckFactMap>,
    pub import_scope: Option<&'a WorkspaceFallbackResolver<'a>>,
    pub defer_suppression: bool,
}

pub type PostgresRunFilesystemRule =
    fn(PostgresFilesystemRequest<'_>) -> Option<Result<Vec<RuleFinding>>>;

pub type PostgresRunDiagnosticsRule =
    fn(PostgresFilesystemRequest<'_>) -> Option<Result<AnalysisDiagnostics>>;

pub type PostgresGraphProjection = OnceLock<Box<dyn Any + Send + Sync>>;

pub struct PostgresGraphRequest<'a> {
    pub request: &'a GraphRuleRequest<'a>,
    pub prepared_graph: Option<&'a PreparedGraphConfig>,
    pub session: Option<&'a AnalysisSession>,
    pub projection: &'a PostgresGraphProjection,
}

pub type PostgresRunGraphRule =
    fn(PostgresGraphRequest<'_>, &mut Vec<RuleFinding>, &mut Vec<RuleFinding>) -> Result<()>;

pub type TableNameFilter<'a> = &'a dyn Fn(&str) -> bool;
pub type LifecycleFirstUnknownType =
    fn(&SchemaCatalog, &RuleDef, TableNameFilter<'_>) -> Option<String>;

pub struct PostgresCatalogIncompleteWarnings {
    pub finite_text_first_unknown_type:
        for<'a> fn(&'a SchemaCatalog, &RuleDef) -> Option<&'a SchemaProvenance>,
    pub table_shape_checks_column_types: fn(&RuleDef) -> bool,
    pub lifecycle_first_unknown_type: LifecycleFirstUnknownType,
    pub catalog_counts_trigger_functions_unresolved: fn(&SchemaCatalog, &RuleDef) -> bool,
}

pub struct PostgresLockInventoryHooks {
    pub require_standalone_application: fn(&NoMistakesConfig) -> Result<()>,
    pub collect_inventory: fn(
        &Path,
        &NoMistakesConfig,
        &[PathBuf],
        &SourceStore,
        &CheckFactMap,
    ) -> Result<LockInventoryReport>,
}

pub type PostgresPreparedRuleRunner = fn(
    &Path,
    &NoMistakesConfig,
    &[PathBuf],
    &SourceStore,
    &CheckFactMap,
) -> Result<Vec<RuleFinding>>;

pub struct PostgresSqlShapePolicyHooks {
    pub requires_schema_catalog: fn(&RuleDef) -> Result<bool>,
    pub uses_schema_evidence: fn(&[String]) -> bool,
    pub catalog_shapes_configured: fn(&[String]) -> bool,
    pub configure_embedded_profile: fn(&mut EmbeddedSqlOptions, &[String]),
    pub run_prepared: PostgresPreparedRuleRunner,
}

pub type PostgresPathMatcher = Box<dyn Fn(&Path, &str) -> bool>;

pub struct PostgresEmptyReplayRequest<'a> {
    pub root: &'a Path,
    pub config: &'a NoMistakesConfig,
    pub rule: &'a RuleDef,
    pub files: &'a [PathBuf],
    pub sources: &'a SourceStore,
    pub facts: &'a CheckFactMap,
    pub catalog: &'a SchemaCatalog,
}

pub type PostgresLockCatalogPredicate =
    fn(&Path, &NoMistakesConfig, &RuleDef, &[PathBuf]) -> Result<bool>;

pub type PostgresUndeclaredExecutorsCheck =
    fn(&Path, &NoMistakesConfig, &str, &[PathBuf], &CheckFactMap) -> Result<Vec<RuleFinding>>;

pub type PostgresUnanalyzableSchemaDiagnostics =
    fn(&Path, &NoMistakesConfig, &[PathBuf], &CheckFactMap) -> Result<AnalysisDiagnostics>;

pub type PostgresUnanalyzableSchemaDiagnosticsForRule =
    fn(&Path, &NoMistakesConfig, &[PathBuf], &CheckFactMap, &str) -> Result<AnalysisDiagnostics>;

pub type PostgresExplainWriteRequiredFiles =
    fn(&Path, &NoMistakesConfig, &[PathBuf], &SourceStore) -> Result<Arc<BTreeSet<PathBuf>>>;

pub type PostgresFactoryEndGroups = Arc<[Arc<[String]>]>;

pub struct PostgresHeldClientHooks {
    pub checkout_methods: fn(&NoMistakesConfig) -> Arc<[String]>,
    pub factory_end_groups: fn(&NoMistakesConfig) -> PostgresFactoryEndGroups,
}

pub struct PostgresRules {
    pub validate: PostgresValidateRule,
    pub run_filesystem: PostgresRunFilesystemRule,
    pub run_diagnostics: PostgresRunDiagnosticsRule,
    pub run_graph: PostgresRunGraphRule,
    pub catalog_incomplete_warnings: PostgresCatalogIncompleteWarnings,
    pub lock_inventory: PostgresLockInventoryHooks,
    pub sql_shape_policy: PostgresSqlShapePolicyHooks,
    pub lock_written_rows_only_requires_catalog: PostgresLockCatalogPredicate,
    pub lock_written_rows_only_uses_migration_evidence: PostgresLockCatalogPredicate,
    pub empty_replay_finding:
        fn(&PostgresEmptyReplayRequest<'_>, &[String]) -> Result<Option<RuleFinding>>,
    pub test_state_mutation_matcher: fn(&RuleDef, bool) -> Result<PostgresPathMatcher>,
    pub benchmark_bounds: fn(&SqlStatementFileFacts, &SchemaCatalog) -> usize,
    pub unanalyzable_schema_diagnostics: PostgresUnanalyzableSchemaDiagnostics,
    pub unanalyzable_schema_diagnostics_for_rule: PostgresUnanalyzableSchemaDiagnosticsForRule,
    pub undeclared_executors_check: PostgresUndeclaredExecutorsCheck,
    pub explain_write_rollback_required_files: PostgresExplainWriteRequiredFiles,
    pub held_client: PostgresHeldClientHooks,
}
