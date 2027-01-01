use crate::postgres::{
    prepared::{PreparedPostgresFacts, PreparedSqlFragment},
    sql_identifier_syntax::SqlCall,
    EmbeddedSqlFileFacts, EmbeddedSqlOptions, SchemaCatalog, SqlObligationVerdict,
    SqlSchemaFileFacts, SqlStatementFileFacts,
};
use no_mistakes_core::codebase::{
    check_facts::{CheckFactMap, SqlSourcePrerequisites},
    postgres_analysis::SqlAdvisoryOwner,
    rules::RuleFinding,
};
use no_mistakes_postgres_engine::HistoryCache;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::Arc,
};

/// PostgreSQL request-fact accessors implemented over `no-mistakes-core`'s `CheckFactMap`.
pub trait CheckFactMapPostgresExt {
    fn postgres(&self) -> &PreparedPostgresFacts;
    fn migration_histories(&self) -> &HistoryCache;
    #[cfg(any(test, feature = "test-support"))]
    fn insert_postgres_schema_file(&mut self, path: PathBuf, schema: Arc<SqlSchemaFileFacts>);
    #[cfg(any(test, feature = "test-support"))]
    fn has_transformed_literal_parse_error(&self, path: &Path) -> bool;
    #[cfg(any(test, feature = "test-support"))]
    fn file_direct_sql_state(&self, path: &Path) -> Option<(bool, bool)>;
    fn postgres_map(&self) -> &super::map::PostgresMapFacts;
    #[cfg(any(test, feature = "test-support"))]
    fn postgres_mut(&mut self) -> &mut PreparedPostgresFacts;
    #[cfg(any(test, feature = "test-support"))]
    fn postgres_catalogs_mut(
        &mut self,
    ) -> &mut BTreeMap<String, Result<Arc<SchemaCatalog>, Arc<anyhow::Error>>>;
    fn query_annotation_prefix(
        &self,
        path: &Path,
        options: &EmbeddedSqlOptions,
        span: (u32, u32),
    ) -> Option<&Option<String>>;
    fn proven_query_annotation_prefix(
        &self,
        path: &Path,
        options: &EmbeddedSqlOptions,
        span: (u32, u32),
    ) -> Option<&Option<String>>;
    fn postgres_schema_file(&self, path: &Path) -> anyhow::Result<&SqlSchemaFileFacts>;
    fn postgres_fragments(
        &self,
        path: &Path,
        profile: &EmbeddedSqlOptions,
    ) -> anyhow::Result<&[PreparedSqlFragment]>;
    fn report_deferred_type(
        &self,
        rule: &str,
        catalog: &SchemaCatalog,
        deferred: no_mistakes_postgres_engine::Deferred,
    );
    fn deferred_postgres_warnings(&self) -> Vec<String>;
    fn validate_saved_catalog_version(&self, path: &str) -> anyhow::Result<()>;
    fn postgres_schema_catalog(&self, path: &str) -> anyhow::Result<&SchemaCatalog>;
    fn postgres_ordering_catalog(&self, path: &str) -> anyhow::Result<&SchemaCatalog>;
    fn has_catalog_projections(&self) -> bool;
    fn catalog_projection_path(&self, alias: &str) -> Option<Option<&str>>;
    fn catalog_report_path<'a>(&'a self, alias: &'a str) -> &'a str;
    fn catalog_matches_path(&self, alias: &str, matches: impl FnOnce(&Path) -> bool) -> bool;
    fn with_catalog_projections(
        &self,
        partial_catalogs: &BTreeSet<String>,
        projection_paths: &BTreeMap<String, Option<String>>,
        catalogs: BTreeMap<String, Arc<SchemaCatalog>>,
    ) -> CheckFactMap;
    fn postgres_readable_schema(&self, path: &Path) -> anyhow::Result<Option<&SqlSchemaFileFacts>>;
    fn postgres_readable_statements(
        &self,
        path: &Path,
        profile: Option<&EmbeddedSqlOptions>,
    ) -> anyhow::Result<Option<&[SqlStatementFileFacts]>>;
    fn resolve_verdict_path(&self, root: &Path, verdict: &SqlObligationVerdict) -> PathBuf;
    fn prepared_low_sql_display_line(
        &self,
        root: &Path,
        verdict: &SqlObligationVerdict,
    ) -> Option<usize>;
    fn baseline_native_statement(&self, path: &Path, position: (usize, usize)) -> Option<String>;
    fn record_baseline_offset(&self, finding: &RuleFinding, sql: &str);
    fn record_baseline_offset_digest(&self, finding: &RuleFinding, digest: String);
    fn record_baseline_advisory_owner(
        &self,
        verdict: &SqlObligationVerdict,
        owner: SqlAdvisoryOwner,
        digest: String,
        legacy_digest: Option<String>,
    );
    fn baseline_advisory_owners(
        &self,
        verdict: &SqlObligationVerdict,
    ) -> Vec<(SqlAdvisoryOwner, String, Option<String>)>;
    fn record_baseline_native_finding(
        &self,
        finding: &RuleFinding,
        path: &Path,
        position: (usize, usize),
    );
    fn record_baseline_sql_gap<'a>(
        &self,
        path: &Path,
        span: (u32, u32),
        line: u32,
        profile: (&EmbeddedSqlOptions, bool),
        sql: impl IntoIterator<Item = &'a str>,
    );
    fn record_baseline_sql_gap_with_exemption<'a>(
        &self,
        path: &Path,
        span: (u32, u32),
        line: u32,
        profile: (&EmbeddedSqlOptions, bool),
        sql: impl IntoIterator<Item = &'a str>,
        exemption: Option<String>,
    );
    fn record_annotation_head_gap<'a>(
        &self,
        path: &Path,
        span: (u32, u32),
        line: u32,
        profile: &EmbeddedSqlOptions,
        sql: impl IntoIterator<Item = &'a str>,
    );
    fn record_low_sql_gap(&self, path: &Path, call: &SqlCall, profile: &EmbeddedSqlOptions);
    fn native_statement_at(
        &self,
        path: &Path,
        point: (usize, usize),
    ) -> Option<&(sqlparser::tokenizer::Span, String)>;
    fn record_baseline_native_offset(
        &self,
        finding: &RuleFinding,
        path: &Path,
        point: (usize, usize),
        cursor: &mut usize,
    );
}

/// PostgreSQL per-file fact accessors implemented over `no-mistakes-core`'s `CheckFileFacts`.
pub trait CheckFileFactsPostgresExt {
    fn embedded_mut(&mut self, index: usize) -> &mut EmbeddedSqlFileFacts;
    fn postgres_if_present(&self) -> Option<&super::file::PostgresFileFacts>;
    fn postgres(&self) -> &super::file::PostgresFileFacts;
    fn postgres_for_policy(&self) -> &super::file::PostgresFileFacts;
    fn postgres_and_source_prerequisites(
        &mut self,
    ) -> (&super::file::PostgresFileFacts, &mut SqlSourcePrerequisites);
    fn postgres_if_present_mut(&mut self) -> Option<&mut super::file::PostgresFileFacts>;
    fn postgres_mut(&mut self) -> &mut super::file::PostgresFileFacts;
}
