//! PostgreSQL check-analysis, preparation, and ratchet modules above `no-mistakes-core`.

pub mod catalog_checks;
pub mod check_analysis;
pub mod collect;
pub mod executed_source;
pub mod executor_warnings;
pub mod manifest_mutation;
pub mod prepared;
pub mod profiles;
pub mod query_annotation;
pub mod ratchet;
pub mod raw_sql_literals;
pub mod sql_identifier_syntax;
pub mod verdict;

pub(crate) use catalog_checks::is_shape_rule;
pub use catalog_checks::{
    catalog_checks, configure_catalog_supplement_plan, has_migration_scope, CatalogCheckInputs,
    CatalogCheckProjection, CatalogCheckRequest,
};
pub use collect::{collect_postgres_facts, collect_prepared_schema_facts};
pub use executed_source::{
    extract_executed_postgres_sql, extract_executed_postgres_sql_report,
    extract_executed_postgres_sql_with_imports,
    extract_executed_postgres_sql_with_imports_and_session,
    extract_executed_postgres_sql_with_session, ExecutedPostgresResolvedImport,
    ExecutedPostgresSource, ExecutedPostgresSql, ExecutedPostgresSqlReport, SqlOutput,
    SqlOutputKind,
};
pub use executor_warnings::{
    configure_executor_warnings, executor_config_warnings, ExecutorWarningScan,
};
pub use no_mistakes_core::codebase::postgres::{
    analyze_conflict_inserts, analyze_conflict_inserts_with_binds, canonical_key, catalog_finding,
    collect_schema_facts, combine_sql_verdicts, compile_sql_include, effective_sql_include,
    executed_query_text, executor_bindings, expression_is_constant, expression_matches,
    extract_create_table_metadata, extract_dml_write_targets, extract_embedded_sql_facts,
    extract_embedded_sql_from_program, extract_embedded_sql_from_source,
    extract_locking_select_metadata, extract_locking_select_metadata_with_placeholders,
    extract_migration_facts, extract_schema_facts, extract_sql_statement_facts,
    extract_sql_statement_facts_for_embedded_call, fail_unanalyzable_sql,
    find_generated_column_writes, has_sql_advice, has_top_level_not_exists_in,
    insert_keyword_count, is_database_call, judge_file, leading_query_annotation,
    load_schema_catalogs, mask_quoted_sql, matches_sql_include, may_have_insert_conflict,
    normalize_schema_catalog_path, order_prefix_matches, parse_postgres_expression,
    parse_postgres_sql, postgres_sql_paths, project_sql_bounds, recovered_sql_needs_insert_check,
    require_catalog_path, sql_evidence_for_call, sql_file_offset_uses, sql_has_offset_clause,
    sql_offset_facts, sql_offset_uses, sql_requires_query_annotation, sql_text,
    summarize_undeclared_executor_types, summarize_unresolved_executor_receivers,
    unanalyzable_sql_mode, AllowEntry, AllowList, CanonicalIndex, CanonicalOrderKey, CatalogCheck,
    CatalogColumn, CatalogCoverage, CatalogEnum, CatalogForeignKey, CatalogFunction,
    CatalogIndexInfo, CatalogIndexKey, CatalogObjectRef, CatalogPolicyDetails, CatalogRowSecurity,
    CatalogTable, CatalogTrigger, CatalogUnique, CatalogView, CategoryCoverage, EmbeddedSqlCall,
    EmbeddedSqlFileFacts, EmbeddedSqlFragment, EmbeddedSqlKind, EmbeddedSqlOptions,
    EmbeddedSqlSourcePosition, EmbeddedSqlVariant, ExecutorSyntax, GeneratedColumnWrite,
    GeneratedKind, GeneratedTable, GeneratedTableColumns, IdempotentCatalog, JoinEquality,
    LockingSelectMetadata, OffsetUse, OpaqueSchemaStatement, PartitionKey, PartitionKeyElement,
    PartitionStrategy, PolicyCommand, PostgresFactError, PostgresFacts, PostgresParseError,
    PostgresSchemaOptions, RecoveredSql, RelationCoverage, RelationKind, ResolvedArbiter,
    SchemaCatalog, SchemaCheckConstraint, SchemaColumn, SchemaCoverageCategory, SchemaForeignKey,
    SchemaGeneratedKind, SchemaIdentityKind, SchemaIndex, SchemaIndexKey, SchemaPrimaryKey,
    SchemaProvenance, SchemaRelation, SchemaRelationKind, SchemaSequence, SchemaState,
    SchemaUniqueConstraint, SqlAddColumnMetadata, SqlAssignmentFact, SqlBareRead, SqlBoundFact,
    SqlBoundInputMode, SqlBoundItem, SqlBoundItemKind, SqlBoundKind, SqlBoundOutput, SqlBoundPin,
    SqlBoundQuery, SqlByteOrigins, SqlColumnClause, SqlColumnMetadata, SqlColumnUseFact,
    SqlConflictArbiter, SqlConflictInsertFact, SqlConflictWhereProof, SqlConjunctFact,
    SqlCountExistenceFact, SqlCreateIndexMetadata, SqlCreateTableMetadata, SqlCursorBound,
    SqlDeclaredIdentifier, SqlDropIndexMetadata, SqlEvidenceKind, SqlExistsSetOpFact,
    SqlForeignKeyMetadata, SqlFunctionCallFact, SqlFunctionClause, SqlIdentifierAssertion,
    SqlIndexParam, SqlInsertFact, SqlLifecycleFacts, SqlLimitFact, SqlLimitValue,
    SqlNamedConstraint, SqlObligationVerdict, SqlOffsetFact, SqlOnConflictAction,
    SqlOnConflictFact, SqlPinSource, SqlPinnedJoinEquality, SqlPinnedRelation, SqlPinnedSource,
    SqlPolicyClause, SqlPolicyClauseUse, SqlQualifiedName, SqlQualifiedRead, SqlQualifiedScope,
    SqlRelationPredicateFact, SqlResidualReason, SqlRuleApplication, SqlScalarReads,
    SqlSchemaEvent, SqlSchemaEventKind, SqlSchemaFileFacts, SqlSelectFact, SqlSettingUse,
    SqlSourceRelation, SqlStatementFileFacts, SqlStatementKind, SqlSweepFact, SqlTableSchemaEvent,
    SqlTriggerEvent, SqlTriggerFact, SqlTriggerPeriod, SqlUnanalyzableStatement,
    SqlUnnamedConstraint, SqlValueForm, SqlVerdictStatus, SqlWriteColumns, SqlWriteFact,
    TriggerColumnWrite, TriggerEvent, TriggerTiming, TrustedSqlTag, UnanalyzableSqlMode,
    UndeclaredExecutorType, UndeclaredExecutorTypeSummary, VisitErased, MAX_EMBEDDED_SQL_VARIANTS,
    PREPARED_EMBEDDED_SQL_RULE_IDS, SCHEMA_CATALOG_RULE_IDS,
};
pub(crate) use no_mistakes_postgres_engine::embedded::helpers::{
    program::{
        exec::{run as run_helper_program, Callee, Callees, Outcome, Ret, MAX_CALL_DEPTH},
        CallArg, Program as HelperProgram,
    },
    splice::{assumes_a_value, splice_grouped as splice_imported_sql_grouped},
    split::compose as compose_sql,
    GivenCall, GivenStep, ImportedSite, PendingImportedSql, SiteArg, SiteKind,
};
pub(crate) use no_mistakes_postgres_engine::embedded::{
    package_name, package_root_for_specifier, project_relative_scoped_facts, retain_unproven_spans,
    MAX_FROZEN_OBJECT_SQL_VARIANTS,
};
pub use no_mistakes_postgres_engine::{catalog, embedded, executor_detachment, on_conflict, types};
pub use no_mistakes_postgres_sql::source::{
    parse_postgres_source, parse_postgres_sources, parse_postgres_sources_with_jobs,
    try_parse_postgres_sources, try_parse_postgres_sources_with_jobs, PostgresSqlDiagnostic,
    PostgresSqlExpression, PostgresSqlExpressionChild, PostgresSqlFacts,
    PostgresSqlFunctionReference, PostgresSqlIdentifier, PostgresSqlName, PostgresSqlPosition,
    PostgresSqlSource, PostgresSqlSpan, PostgresSqlStatement, PostgresSqlStatementKind,
};
pub(crate) use no_mistakes_postgres_sql::sql_include_policy::profile_sql_include;
pub use no_mistakes_postgres_sql::{
    annotation, conflict, dml, function_calls, idents, locking, migration, offset, parse, schema,
    source, sql_include_policy, statement_facts, statements,
};
pub use prepared::supports_non_ts_sql;
pub(crate) use profiles::plan::assign_check_embedded_sql_options;
pub use profiles::scans::{EmbeddedSqlRuleScan, EmbeddedSqlRuleScans};
pub use profiles::{
    assign_prepared_embedded_sql_options, configure_lock_inventory_helper_call_sites,
    configure_prepared_postgres_plan, configured_embedded_sql_options,
    configured_embedded_sql_options_for_checks, configured_schema_catalog_paths,
    embedded_profile_for_rule, helper_call_site_files, prepare_embedded_sql_facts,
    prepare_rule_sql_facts, source_matcher, validate_embedded_sql_rule_options,
};
pub use sql_identifier_syntax::plan::SqlIdentifierScans;
pub use verdict::{record_sql_policy_verdicts, SqlBranchJudgment, SqlPolicyVerdictContext};

#[cfg(test)]
mod collect_fixture_errors_tests;
#[cfg(test)]
mod sql_integration_tests;
#[cfg(test)]
mod tests;
