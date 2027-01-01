//! PostgreSQL schema and embedded-SQL fact types and engine helpers.
//!
//! Check rules consume these facts instead of re-parsing SQL or TypeScript.
//! Analysis preparation and hook registration live in `no-mistakes-register-postgres`.

pub use conflict::may_have_insert_conflict;
pub use function_calls::{SqlFunctionCallFact, SqlFunctionClause};
pub(crate) use no_mistakes_postgres_engine::catalog;
pub use no_mistakes_postgres_engine::embedded;
pub(crate) use no_mistakes_postgres_engine::on_conflict;
pub(crate) use no_mistakes_postgres_sql::annotation;
pub(crate) use no_mistakes_postgres_sql::conflict;
pub use no_mistakes_postgres_sql::dml;
pub(crate) use no_mistakes_postgres_sql::function_calls;
pub use no_mistakes_postgres_sql::idents;
pub(crate) use no_mistakes_postgres_sql::locking;
pub(crate) use no_mistakes_postgres_sql::migration;
pub(crate) use no_mistakes_postgres_sql::offset;
pub(crate) use no_mistakes_postgres_sql::parse;
pub use offset::sql_offset_facts;
pub mod collect;
pub mod prepared;
mod rule_options;
pub use crate::config::v2::schema::postgres_executors::PREPARED_EMBEDDED_SQL_RULE_IDS;
pub use annotation::{leading_query_annotation, sql_requires_query_annotation};
#[doc(hidden)]
pub use catalog::normalize_catalog_path as normalize_schema_catalog_path;
pub use catalog::{
    canonical_key, catalog_finding, expression_matches, order_prefix_matches,
    parse_postgres_expression, require_catalog_path, AllowEntry, AllowList, CanonicalIndex,
    CanonicalOrderKey, CatalogCheck, CatalogColumn, CatalogCoverage, CatalogEnum,
    CatalogForeignKey, CatalogFunction, CatalogIndexInfo, CatalogIndexKey, CatalogObjectRef,
    CatalogPolicyDetails, CatalogRowSecurity, CatalogTable, CatalogTrigger, CatalogUnique,
    CatalogView, GeneratedKind, PartitionKey, PartitionKeyElement, PartitionStrategy,
    PolicyCommand, RelationKind, ResolvedArbiter, SchemaCatalog, TriggerColumnWrite, TriggerEvent,
    TriggerTiming,
};
pub use collect::{
    collect_schema_facts, compile_sql_include, extract_embedded_sql_facts, extract_schema_facts,
    matches_sql_include, matches_sql_include_relative, postgres_sql_paths,
};
pub use conflict::{
    analyze_conflict_inserts, analyze_conflict_inserts_with_binds, expression_is_constant,
    SqlConflictInsertFact, SqlConflictTarget, SqlInsertSourceShape, SqlPinnedJoinEquality,
    SqlPinnedRelation, SqlPinnedSource, SqlSourceRelation,
};
pub use dml::{
    extract_dml_write_targets, find_generated_column_writes, GeneratedColumnWrite, GeneratedTable,
    GeneratedTableColumns,
};
pub use embedded::recovered_sql_needs_insert_check;
pub use embedded::undeclared::summarize_unresolved_executor_receivers;
pub use embedded::walk::resolve::functions::provenance::RecoveredSql;
pub use embedded::{
    executed_query_text, executor_bindings, extract_embedded_sql_from_program,
    extract_embedded_sql_from_source, is_database_call, sql_text,
    summarize_undeclared_executor_types, EmbeddedSqlCall, EmbeddedSqlFileFacts,
    EmbeddedSqlFragment, EmbeddedSqlKind, EmbeddedSqlOptions, EmbeddedSqlSourcePosition,
    EmbeddedSqlVariant, SqlByteOrigins, SqlIdentifierAssertion, TrustedSqlTag,
    UndeclaredExecutorType, UndeclaredExecutorTypeSummary, MAX_EMBEDDED_SQL_VARIANTS,
};
pub use locking::{
    extract_locking_select_metadata, extract_locking_select_metadata_with_placeholders,
    JoinEquality, LockingSelectMetadata,
};
pub use migration::extract_migration_facts;
pub use no_mistakes_postgres_engine::options::ExecutorSyntax;
pub use no_mistakes_postgres_engine::profiles::{load_schema_catalogs, SCHEMA_CATALOG_RULE_IDS};
pub use no_mistakes_postgres_engine::statements;
pub(crate) use no_mistakes_postgres_engine::types;
#[doc(hidden)]
pub use no_mistakes_postgres_sql::erased_visit::VisitErased;
pub(crate) use no_mistakes_postgres_sql::schema;
pub(crate) use no_mistakes_postgres_sql::source;
pub(crate) use no_mistakes_postgres_sql::sql_include_policy;
pub use no_mistakes_postgres_sql::statement_facts;
pub use offset::{
    sql_file_offset_uses, sql_has_offset_clause, sql_offset_uses, OffsetUse, SqlOffsetFact,
};
pub use on_conflict::{judge_file, Catalog as IdempotentCatalog};
pub use parse::{parse_postgres_sql, PostgresParseError};
pub use rule_options::fail_unanalyzable_sql;
pub use rule_options::{has_sql_advice, unanalyzable_sql_mode, UnanalyzableSqlMode};
pub use statement_facts::SqlLifecycleFacts;
pub use statements::project_bounds as project_sql_bounds;
#[doc(hidden)]
pub use types::{SqlPolicyClause, SqlPolicyClauseUse};
mod verdict;
pub use crate::codebase::postgres_analysis::{
    CatalogCheckInputs, CatalogCheckProjection, CatalogCheckRequest,
};
pub use no_mistakes_postgres_sql::{
    CategoryCoverage, OpaqueSchemaStatement, RelationCoverage, SchemaCheckConstraint, SchemaColumn,
    SchemaCoverageCategory, SchemaForeignKey, SchemaGeneratedKind, SchemaIdentityKind, SchemaIndex,
    SchemaIndexKey, SchemaPrimaryKey, SchemaProvenance, SchemaRelation, SchemaRelationKind,
    SchemaSequence, SchemaState, SchemaUniqueConstraint, SqlQualifiedName, SqlSchemaEvent,
    SqlSchemaEventKind,
};
pub use prepared::supports_non_ts_sql;
pub use schema::extract_create_table_metadata;
pub use source::*;
pub use sql_include_policy::effective_sql_include;
pub use statements::{
    extract_sql_statement_facts, extract_sql_statement_facts_for_embedded_call,
    has_top_level_not_exists_in, insert_keyword_count, mask_quoted_sql, SqlAssignmentFact,
    SqlBareRead, SqlBoundFact, SqlBoundInputMode, SqlBoundItem, SqlBoundItemKind, SqlBoundKind,
    SqlBoundOutput, SqlBoundPin, SqlBoundQuery, SqlColumnClause, SqlColumnUseFact,
    SqlConflictArbiter, SqlConflictWhereProof, SqlConjunctFact, SqlCountExistenceFact,
    SqlCursorBound, SqlExistsSetOpFact, SqlInsertFact, SqlLimitFact, SqlLimitValue,
    SqlOnConflictAction, SqlOnConflictFact, SqlPinSource, SqlQualifiedRead, SqlQualifiedScope,
    SqlRelationPredicateFact, SqlScalarReads, SqlSelectFact, SqlStatementFileFacts, SqlSweepFact,
    SqlTriggerEvent, SqlTriggerFact, SqlTriggerPeriod, SqlValueForm, SqlWriteColumns, SqlWriteFact,
};
pub use types::{
    PostgresFactError, PostgresFacts, PostgresSchemaOptions, SqlAddColumnMetadata,
    SqlColumnMetadata, SqlCreateIndexMetadata, SqlCreateTableMetadata, SqlDeclaredIdentifier,
    SqlDropIndexMetadata, SqlForeignKeyMetadata, SqlIndexParam, SqlNamedConstraint,
    SqlSchemaFileFacts, SqlSettingUse, SqlStatementKind, SqlTableSchemaEvent,
    SqlUnanalyzableStatement, SqlUnnamedConstraint,
};
pub use verdict::{
    combine_sql_verdicts, sql_evidence_for_call, SqlEvidenceKind, SqlObligationVerdict,
    SqlResidualReason, SqlRuleApplication, SqlVerdictStatus,
};

impl no_mistakes_postgres_engine::query_annotation::modules::ModuleFacts
    for crate::codebase::ts_source::facts::TsFileFacts
{
    fn imported_bindings(&self) -> &[no_mistakes_ts_facts::extract::ImportedBinding] {
        &self.imported_bindings
    }
    fn exported_bindings(&self) -> &[no_mistakes_ts_facts::extract::ExportedBinding] {
        &self.exported_bindings
    }
    fn imports(&self) -> &[no_mistakes_ts_facts::extract::ExtractedImport] {
        &self.imports
    }
    fn eager_require_specifiers(&self) -> &[String] {
        &self.eager_require_specifiers
    }
    fn star_reexport_specifiers(&self) -> &[String] {
        &self.star_reexport_specifiers
    }
}

#[cfg(test)]
pub(crate) mod tests;
