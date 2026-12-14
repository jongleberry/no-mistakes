//! PostgreSQL schema and embedded-SQL fact sources.
//!
//! Check rules consume these facts instead of re-parsing SQL or TypeScript.

pub(crate) use no_mistakes_postgres_engine::catalog;
pub(crate) use no_mistakes_postgres_sql::annotation;
pub(crate) mod check_analysis;
mod collect;
pub(crate) mod generated_replay;
pub(crate) use conflict::may_have_insert_conflict;
pub use function_calls::{SqlFunctionCallFact, SqlFunctionClause};
pub(crate) use no_mistakes_postgres_engine::embedded;
pub(crate) use no_mistakes_postgres_engine::executor_detachment;
pub(crate) use no_mistakes_postgres_sql::conflict;
pub use no_mistakes_postgres_sql::dml;
pub(crate) use no_mistakes_postgres_sql::function_calls;
pub(crate) use no_mistakes_postgres_sql::idents;
pub(crate) use no_mistakes_postgres_sql::locking;
pub(crate) use no_mistakes_postgres_sql::migration;
pub(crate) use no_mistakes_postgres_sql::migration_order;
pub(crate) mod query_annotation;
pub(crate) use migration_order::cmp_sql_rel;
pub(crate) use no_mistakes_postgres_engine::on_conflict;
pub(crate) use no_mistakes_postgres_sql::offset;
pub(crate) use no_mistakes_postgres_sql::parse;
pub(crate) use no_mistakes_postgres_sql::predicate_normalization;
pub(crate) use offset::sql_offset_facts;
pub(crate) mod prepared;
mod profiles;
pub(crate) use profiles::plan::assign_check_embedded_sql_options;
pub(crate) mod ratchet;
#[doc(hidden)]
pub use profiles::configure_lock_inventory_helper_call_sites;
pub(crate) use profiles::helper_call_site_files;
mod rule_options;
pub(crate) use no_mistakes_postgres_sql::schema;
pub(crate) use no_mistakes_postgres_sql::source;
pub(crate) mod sql_identifier_syntax;
pub use annotation::{leading_query_annotation, sql_requires_query_annotation};
pub use no_mistakes_postgres_engine::statements;
pub(crate) use no_mistakes_postgres_engine::types;
pub(crate) use no_mistakes_postgres_sql::sql_include_policy;
pub(crate) use no_mistakes_postgres_sql::statement_facts;
pub use sql_identifier_syntax::plan::SqlIdentifierScans;
pub use statement_facts::SqlLifecycleFacts;
pub(crate) use statements::project_bounds as project_sql_bounds;
#[doc(hidden)]
pub use types::{SqlPolicyClause, SqlPolicyClauseUse};
mod executed_source;
pub(crate) use catalog::decoded_parts;
pub(crate) use catalog::normalize_catalog_path as normalize_schema_catalog_path;
pub(crate) use catalog::normalize_identifier as normalize_catalog_identifier;
pub use catalog::{
    canonical_key, catalog_finding, expression_matches, order_prefix_matches,
    parse_postgres_expression, require_catalog_path, AllowEntry, AllowList, CanonicalIndex,
    CanonicalOrderKey, CatalogCheck, CatalogColumn, CatalogCoverage, CatalogEnum,
    CatalogForeignKey, CatalogFunction, CatalogIndexInfo, CatalogIndexKey, CatalogObjectRef,
    CatalogTable, CatalogTrigger, CatalogUnique, CatalogView, GeneratedKind, PartitionKey,
    PartitionKeyElement, PartitionStrategy, RelationKind, ResolvedArbiter, SchemaCatalog,
    TriggerColumnWrite, TriggerEvent, TriggerTiming,
};
pub(crate) use catalog::{CatalogTriggerWrite, CatalogTriggerWrites};
pub use collect::{
    collect_postgres_facts, collect_schema_facts, extract_embedded_sql_facts, extract_schema_facts,
    postgres_sql_paths,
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
pub(crate) use embedded::helpers::{
    program::{
        exec::{run as run_helper_program, Callee, Callees, Outcome, Ret, MAX_CALL_DEPTH},
        Program as HelperProgram,
    },
    splice::splice_grouped as splice_imported_sql_grouped,
    ImportedSite, PendingImportedSql, SiteArg, SiteKind,
};
pub(crate) use embedded::walk::resolve::functions::provenance::RecoveredSql;
pub use embedded::{
    executed_query_text, executor_bindings, extract_embedded_sql_from_program,
    extract_embedded_sql_from_source, is_database_call, sql_text,
    summarize_undeclared_executor_types, EmbeddedSqlCall, EmbeddedSqlFileFacts,
    EmbeddedSqlFragment, EmbeddedSqlKind, EmbeddedSqlOptions, EmbeddedSqlSourcePosition,
    EmbeddedSqlVariant, SqlByteOrigins, SqlIdentifierAssertion, TrustedSqlTag,
    UndeclaredExecutorType, UndeclaredExecutorTypeSummary, MAX_EMBEDDED_SQL_VARIANTS,
};
pub(crate) use embedded::{
    package_name, package_root_for_specifier, project_relative_scoped_facts, retain_unproven_spans,
    MAX_FROZEN_OBJECT_SQL_VARIANTS,
};
pub(crate) use embedded::{
    recovered_sql_may_select, recovered_sql_may_write_columns, recovered_sql_needs_insert_check,
};
pub use executed_source::{
    extract_executed_postgres_sql, extract_executed_postgres_sql_report,
    extract_executed_postgres_sql_with_imports, ExecutedPostgresResolvedImport,
    ExecutedPostgresSource, ExecutedPostgresSql, ExecutedPostgresSqlReport,
};
pub use executed_source::{
    extract_executed_postgres_sql_with_imports_and_session,
    extract_executed_postgres_sql_with_session,
};
pub use locking::{
    extract_locking_select_metadata, extract_locking_select_metadata_with_placeholders,
    JoinEquality, LockingSelectMetadata,
};
pub use migration::extract_migration_facts;
pub(crate) use migration::{SUPPORTED_KINDS, TRANSACTION_CONTROL_KINDS};
#[doc(hidden)]
pub use no_mistakes_postgres_sql::erased_visit::VisitErased;
pub use offset::{
    sql_file_offset_uses, sql_has_offset_clause, sql_offset_uses, OffsetUse, SqlOffsetFact,
};
pub use on_conflict::{judge_file, Catalog as IdempotentCatalog};
pub use parse::{parse_postgres_sql, PostgresParseError};
pub use profiles::scans::{EmbeddedSqlRuleScan, EmbeddedSqlRuleScans};
pub use profiles::{
    assign_prepared_embedded_sql_options, configure_prepared_postgres_plan,
    configured_embedded_sql_options_for_checks, configured_schema_catalog_paths,
    PREPARED_EMBEDDED_SQL_RULE_IDS, SCHEMA_CATALOG_RULE_IDS,
};
pub(crate) use profiles::{
    configured_embedded_sql_options, embedded_profile_for_rule, load_schema_catalogs,
    prepare_embedded_sql_facts, prepare_rule_sql_facts, validate_embedded_sql_rule_options,
};
pub use rule_options::fail_unanalyzable_sql;
pub use rule_options::{has_sql_advice, unanalyzable_sql_mode, UnanalyzableSqlMode};
mod executor_warnings;
#[doc(hidden)]
pub use executor_warnings::{
    configure_executor_warnings, executor_config_warnings, ExecutorWarningScan,
};
mod verdict;
pub(crate) use no_mistakes_postgres_sql::SqlInnerScopePredicateFact;
pub use no_mistakes_postgres_sql::{
    CategoryCoverage, OpaqueSchemaStatement, RelationCoverage, SchemaCheckConstraint, SchemaColumn,
    SchemaCoverageCategory, SchemaForeignKey, SchemaGeneratedKind, SchemaIdentityKind, SchemaIndex,
    SchemaIndexKey, SchemaPrimaryKey, SchemaProvenance, SchemaRelation, SchemaRelationKind,
    SchemaSequence, SchemaState, SchemaUniqueConstraint, SqlQualifiedName, SqlSchemaEvent,
    SqlSchemaEventKind,
};
pub use schema::extract_create_table_metadata;
pub use source::*;
pub(crate) use sql_include_policy::{effective_sql_include, profile_sql_include};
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
pub(crate) use verdict::sql_evidence_for_call;
pub use verdict::{
    combine_sql_verdicts, record_sql_policy_verdicts, SqlBranchJudgment, SqlEvidenceKind,
    SqlObligationVerdict, SqlPolicyVerdictContext, SqlRuleApplication, SqlVerdictStatus,
};

#[cfg(test)]
pub(crate) mod tests;
pub(crate) use collect::{
    collect_prepared_schema_facts, compile_sql_include, matches_sql_include,
    matches_sql_include_relative,
};
pub use embedded::undeclared::summarize_unresolved_executor_receivers;
pub(crate) use on_conflict::judge_subcheck as judge_idempotent_subcheck;
pub(crate) use on_conflict::{judge_file_with_prepared_triggers, InstalledTriggers};

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod catalog_table_scope_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod collect_fixture_errors_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod configured_sql_tag_tests;
#[cfg(test)]
mod sql_integration_tests;
pub(crate) use prepared::supports_non_ts_sql;
mod catalog_checks;
pub(crate) use catalog_checks::is_shape_rule;
#[doc(hidden)]
pub use catalog_checks::{
    catalog_checks, configure_catalog_supplement_plan, has_migration_scope, CatalogCheckInputs,
    CatalogCheckProjection, CatalogCheckRequest,
};
