use super::ext::CheckFactMapPostgresExt;
use super::map::{self, PostgresMapFacts};
use crate::postgres::{
    prepared::{PreparedPostgresFacts, PreparedSqlFragment},
    ratchet::{advisory, gaps},
    sql_identifier_syntax::SqlCall,
    EmbeddedSqlOptions, SchemaCatalog, SqlObligationVerdict, SqlSchemaFileFacts,
    SqlStatementFileFacts,
};
use no_mistakes_core::codebase::{
    check_facts::CheckFactMap, postgres_analysis::SqlAdvisoryOwner, rules::RuleFinding,
};
use no_mistakes_postgres_engine::{Deferred, HistoryCache};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::Arc,
};

type Opts = EmbeddedSqlOptions;
type Verdict = SqlObligationVerdict;
type Pos = (usize, usize);
type Span = (u32, u32);
#[cfg(any(test, feature = "test-support"))]
type Catalogs = BTreeMap<String, Result<Arc<SchemaCatalog>, Arc<anyhow::Error>>>;
type OwnerRow = (SqlAdvisoryOwner, String, Option<String>);
type StrMap = BTreeMap<String, Option<String>>;
type StrSet = BTreeSet<String>;
type OptSql<'a> = anyhow::Result<Option<&'a [SqlStatementFileFacts]>>;
type OptSchema<'a> = anyhow::Result<Option<&'a SqlSchemaFileFacts>>;

impl CheckFactMapPostgresExt for CheckFactMap {
    fn postgres(&self) -> &PreparedPostgresFacts {
        map::postgres(self)
    }
    fn migration_histories(&self) -> &HistoryCache {
        map::migration_histories(self)
    }
    #[cfg(any(test, feature = "test-support"))]
    fn insert_postgres_schema_file(&mut self, p: PathBuf, s: Arc<SqlSchemaFileFacts>) {
        map::insert_postgres_schema_file(self, p, s);
    }
    #[cfg(any(test, feature = "test-support"))]
    fn has_transformed_literal_parse_error(&self, p: &Path) -> bool {
        map::has_transformed_literal_parse_error(self, p)
    }
    #[cfg(any(test, feature = "test-support"))]
    fn file_direct_sql_state(&self, p: &Path) -> Option<(bool, bool)> {
        map::file_direct_sql_state(self, p)
    }
    fn postgres_map(&self) -> &PostgresMapFacts {
        map::postgres_map(self)
    }
    #[cfg(any(test, feature = "test-support"))]
    fn postgres_mut(&mut self) -> &mut PreparedPostgresFacts {
        map::postgres_mut(self)
    }
    #[cfg(any(test, feature = "test-support"))]
    fn postgres_catalogs_mut(&mut self) -> &mut Catalogs {
        map::postgres_catalogs_mut(self)
    }
    fn query_annotation_prefix(&self, p: &Path, o: &Opts, s: Span) -> Option<&Option<String>> {
        map::query_annotation_prefix(self, p, o, s)
    }
    fn proven_query_annotation_prefix(
        &self,
        p: &Path,
        o: &Opts,
        s: Span,
    ) -> Option<&Option<String>> {
        map::proven_query_annotation_prefix(self, p, o, s)
    }
    fn postgres_schema_file(&self, p: &Path) -> anyhow::Result<&SqlSchemaFileFacts> {
        map::postgres_schema_file(self, p)
    }
    fn postgres_fragments(&self, p: &Path, pr: &Opts) -> anyhow::Result<&[PreparedSqlFragment]> {
        map::postgres_fragments(self, p, pr)
    }
    fn report_deferred_type(&self, r: &str, c: &SchemaCatalog, d: Deferred) {
        map::report_deferred_type(self, r, c, d);
    }
    fn deferred_postgres_warnings(&self) -> Vec<String> {
        map::deferred_postgres_warnings(self)
    }
    fn validate_saved_catalog_version(&self, p: &str) -> anyhow::Result<()> {
        map::validate_saved_catalog_version(self, p)
    }
    fn postgres_schema_catalog(&self, p: &str) -> anyhow::Result<&SchemaCatalog> {
        map::postgres_schema_catalog(self, p)
    }
    fn postgres_ordering_catalog(&self, p: &str) -> anyhow::Result<&SchemaCatalog> {
        map::postgres_ordering_catalog(self, p)
    }
    fn has_catalog_projections(&self) -> bool {
        map::has_catalog_projections(self)
    }
    fn catalog_projection_path(&self, a: &str) -> Option<Option<&str>> {
        map::catalog_projection_path(self, a)
    }
    fn catalog_report_path<'a>(&'a self, a: &'a str) -> &'a str {
        map::catalog_report_path(self, a)
    }
    fn catalog_matches_path(&self, a: &str, m: impl FnOnce(&Path) -> bool) -> bool {
        map::catalog_matches_path(self, a, m)
    }
    fn with_catalog_projections(
        &self,
        pt: &StrSet,
        pp: &StrMap,
        c: BTreeMap<String, Arc<SchemaCatalog>>,
    ) -> CheckFactMap {
        map::with_catalog_projections(self, pt, pp, c)
    }
    fn postgres_readable_schema(&self, p: &Path) -> OptSchema<'_> {
        map::postgres_readable_schema(self, p)
    }
    fn postgres_readable_statements(&self, p: &Path, pr: Option<&Opts>) -> OptSql<'_> {
        map::postgres_readable_statements(self, p, pr)
    }
    fn resolve_verdict_path(&self, r: &Path, v: &Verdict) -> PathBuf {
        map::resolve_verdict_path(self, r, v)
    }
    fn prepared_low_sql_display_line(&self, r: &Path, v: &Verdict) -> Option<usize> {
        map::prepared_low_sql_display_line(self, r, v)
    }
    fn baseline_native_statement(&self, p: &Path, pt: Pos) -> Option<String> {
        advisory::baseline_native_statement(self, p, pt)
    }
    fn record_baseline_offset(&self, f: &RuleFinding, s: &str) {
        advisory::record_baseline_offset(self, f, s);
    }
    fn record_baseline_offset_digest(&self, f: &RuleFinding, d: String) {
        advisory::record_baseline_offset_digest(self, f, d);
    }
    fn record_baseline_advisory_owner(
        &self,
        v: &Verdict,
        o: SqlAdvisoryOwner,
        d: String,
        l: Option<String>,
    ) {
        advisory::record_baseline_advisory_owner(self, v, o, d, l);
    }
    fn baseline_advisory_owners(&self, v: &Verdict) -> Vec<OwnerRow> {
        advisory::baseline_advisory_owners(self, v)
    }
    fn record_baseline_native_finding(&self, f: &RuleFinding, p: &Path, pt: Pos) {
        advisory::record_baseline_native_finding(self, f, p, pt);
    }
    fn record_baseline_sql_gap<'a>(
        &self,
        p: &Path,
        s: Span,
        l: u32,
        pr: (&Opts, bool),
        sql: impl IntoIterator<Item = &'a str>,
    ) {
        gaps::record_baseline_sql_gap(self, p, s, l, pr, sql);
    }
    fn record_baseline_sql_gap_with_exemption<'a>(
        &self,
        p: &Path,
        s: Span,
        l: u32,
        pr: (&Opts, bool),
        sql: impl IntoIterator<Item = &'a str>,
        ex: Option<String>,
    ) {
        gaps::record_baseline_sql_gap_with_exemption(self, p, s, l, pr, sql, ex);
    }
    fn record_annotation_head_gap<'a>(
        &self,
        p: &Path,
        s: Span,
        l: u32,
        pr: &Opts,
        sql: impl IntoIterator<Item = &'a str>,
    ) {
        gaps::record_annotation_head_gap(self, p, s, l, pr, sql);
    }
    fn record_low_sql_gap(&self, p: &Path, c: &SqlCall, pr: &Opts) {
        gaps::record_low_sql_gap(self, p, c, pr);
    }
    fn native_statement_at(
        &self,
        p: &Path,
        pt: Pos,
    ) -> Option<&(sqlparser::tokenizer::Span, String)> {
        advisory::line::native_statement_at(self, p, pt)
    }
    fn record_baseline_native_offset(&self, f: &RuleFinding, p: &Path, pt: Pos, c: &mut usize) {
        advisory::line::record_baseline_native_offset(self, f, p, pt, c);
    }
}
