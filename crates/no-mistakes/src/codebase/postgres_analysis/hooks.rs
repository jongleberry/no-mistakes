use super::types::{
    CatalogCheckInputs, CatalogCheckProjection, DirectiveSqlSite, EmbeddedSqlParseFailure,
    FileInput, FilePayload, LiteralSupport, MapPayload, RatchetSqlSite, RecoveryPath,
    SqlAdvisoryOwner, UnprovenMemberQuerySite,
};
use super::verdict::SqlObligationVerdict;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::{CheckFactMap, CheckFactPlan, CheckFactVariant, CheckFileFacts};
use crate::codebase::check_outcome::CheckFailure;
use crate::codebase::ts_resolver::TsConfigCatalog;
use crate::codebase::ts_source::{FileIdMap, SourceStore, VisiblePathSnapshot};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_postgres_engine::{
    options::EmbeddedSqlOptions, EmbeddedSqlFileFacts, SchemaCatalog, SqlStatementFileFacts,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub type CollectProgram = fn(
    Option<&SourceStore>,
    &CheckFactVariant<'_>,
    FileInput<'_, '_>,
    Option<Arc<str>>,
) -> CheckFileFacts;
pub type FileSelection = fn(&Path, &Path, &CheckFactPlan) -> bool;
pub type Project = fn(
    &AnalysisSession,
    &Path,
    &SourceStore,
    Option<&TsConfigCatalog>,
    &mut FileIdMap<CheckFileFacts>,
    LiteralSupport<'_>,
) -> u32;
pub type Prepare = fn(&Path, &SourceStore, &CheckFactPlan, &CheckFactMap) -> MapPayload;
pub type UnprovenSites = fn(&Path, &FileIdMap<Arc<CheckFileFacts>>) -> Vec<UnprovenMemberQuerySite>;
pub type CountUnproven = fn(&FileIdMap<Arc<CheckFileFacts>>) -> u32;
pub type ConfigurePlan = fn(&Path, &NoMistakesConfig, &mut CheckFactPlan) -> Result<()>;
pub type ConfigureScope =
    fn(&Path, &NoMistakesConfig, &VisiblePathSnapshot, &mut CheckFactPlan) -> Result<()>;
pub type RatchetSites = fn(&Path, &SourceStore, &CheckFactMap) -> Vec<RatchetSqlSite>;
pub type RatchetSqlDigest = fn(&Path, &CheckFactMap, &SqlObligationVerdict) -> Option<String>;
pub type RatchetSqlLineDigest =
    fn(&Path, &CheckFactMap, usize, Option<(u32, u32)>) -> Option<String>;
pub type EmbeddedSqlLookup =
    for<'a> fn(&'a CheckFactMap, &Path, &EmbeddedSqlOptions) -> Result<&'a EmbeddedSqlFileFacts>;
pub type StatementsLookup = for<'a> fn(
    &'a CheckFactMap,
    &Path,
    Option<&EmbeddedSqlOptions>,
) -> Result<&'a [SqlStatementFileFacts]>;
pub type LowSqlEmbedded = for<'a> fn(
    &'a CheckFactMap,
    &Path,
    &EmbeddedSqlOptions,
    &str,
    usize,
) -> Result<&'a EmbeddedSqlFileFacts>;
pub type LowSqlStatements = for<'a> fn(
    &'a CheckFactMap,
    &Path,
    &EmbeddedSqlOptions,
    &str,
    usize,
) -> Result<&'a [SqlStatementFileFacts]>;
pub type PrepareRuleSqlFacts =
    fn(&Path, &[PathBuf], Arc<SourceStore>, &NoMistakesConfig, &[&str]) -> Result<CheckFactMap>;
pub type PrepareEmbeddedSqlFacts =
    fn(&Path, &[PathBuf], Arc<SourceStore>, Vec<EmbeddedSqlOptions>, Vec<String>) -> CheckFactMap;
pub type CatalogMatchesPath = fn(&CheckFactMap, &str, &dyn Fn(&Path) -> bool) -> bool;
pub type SchemaCatalogLookup = for<'a> fn(&'a CheckFactMap, &str) -> Result<&'a SchemaCatalog>;
pub type CatalogReportPath = for<'a> fn(&'a CheckFactMap, &'a str) -> &'a str;
pub type AdvisoryOwnersLookup =
    fn(&CheckFactMap, &SqlObligationVerdict) -> Vec<(SqlAdvisoryOwner, String, Option<String>)>;
pub type CollectDirectiveSqlSites = fn(
    &CheckFactMap,
    &Path,
    &str,
    usize,
    &[EmbeddedSqlOptions],
    &SourceStore,
) -> Vec<DirectiveSqlSite>;

pub type SourceMatcher = Box<dyn Fn(&Path, &str) -> bool>;
pub type SourceMatcherFactory = fn(&NoMistakesConfig, &RuleDef) -> Result<SourceMatcher>;

pub struct Hooks {
    pub ratchet_sites: RatchetSites,
    pub ratchet_input_failures: fn(&CheckFactMap) -> Vec<CheckFailure>,
    pub ratchet_sql_digest: RatchetSqlDigest,
    pub ratchet_sql_line_digest: RatchetSqlLineDigest,
    #[doc(hidden)]
    pub collect_program: CollectProgram,
    pub retain_source: FileSelection,
    pub recover_program: fn(FileInput<'_, '_>, RecoveryPath) -> FilePayload,
    pub failed_source: fn(&Path, &Path, &CheckFactPlan) -> FilePayload,
    pub project: Project,
    pub prepare: Prepare,
    pub count_unproven: CountUnproven,
    pub unproven_sites: UnprovenSites,
    pub needs_import_support: fn(&CheckFileFacts) -> bool,
    pub needs_importer_evidence: fn(&CheckFileFacts) -> bool,
    pub literal_import_specifiers: fn(&CheckFileFacts, bool) -> Vec<String>,
    pub configure_profiles: ConfigurePlan,
    pub configure_plan: ConfigurePlan,
    pub configure_helper_scope: ConfigureScope,
    pub configure_catalog_supplement: fn(&NoMistakesConfig, &mut CheckFactPlan, bool) -> Result<()>,
    pub assign_embedded_sql_options: fn(&NoMistakesConfig, &mut CheckFactPlan) -> Result<()>,
    pub configured_embedded_sql_options:
        fn(&NoMistakesConfig, &[&str]) -> Result<Vec<EmbeddedSqlOptions>>,
    pub configured_schema_catalog_paths: fn(&NoMistakesConfig, &[&str]) -> Result<Vec<String>>,
    pub helper_call_site_files: fn(&Path, &NoMistakesConfig, &[PathBuf]) -> Result<Vec<PathBuf>>,
    pub has_migration_scope: fn(&NoMistakesConfig, &RuleDef) -> bool,
    pub is_shape_rule: fn(&str) -> bool,
    pub has_sql_advice: fn(&NoMistakesConfig) -> bool,
    pub executor_config_warnings: fn(&Path, &CheckFactMap) -> Vec<String>,
    pub prepare_rule_sql_facts: PrepareRuleSqlFacts,
    pub prepare_embedded_sql_facts: PrepareEmbeddedSqlFacts,
    pub embedded_sql: EmbeddedSqlLookup,
    pub postgres_statements: StatementsLookup,
    pub low_sql_embedded: LowSqlEmbedded,
    pub low_sql_statements: LowSqlStatements,
    pub embedded_parse_failures: fn(&CheckFactMap) -> &[EmbeddedSqlParseFailure],
    pub has_explain_write_rollback: fn(&CheckFactMap, &Path) -> bool,
    pub has_catalog_projections: fn(&CheckFactMap) -> bool,
    pub catalog_checks: fn(CatalogCheckInputs<'_>) -> Result<Option<CatalogCheckProjection>>,
    pub catalog_report_path: CatalogReportPath,
    pub catalog_matches_path: CatalogMatchesPath,
    pub postgres_schema_catalog: SchemaCatalogLookup,
    pub deferred_postgres_warnings: fn(&CheckFactMap) -> Vec<String>,
    pub prepared_low_sql_display_line:
        fn(&CheckFactMap, &Path, &SqlObligationVerdict) -> Option<usize>,
    pub baseline_advisory_owners: AdvisoryOwnersLookup,
    pub collect_directive_sql_sites: CollectDirectiveSqlSites,
    pub low_statement_policy_supports: fn(&str) -> bool,
    pub write_sql_paths: fn(&Path, &[PathBuf], &CheckFactPlan) -> Vec<PathBuf>,
    pub source_matcher: SourceMatcherFactory,
}
