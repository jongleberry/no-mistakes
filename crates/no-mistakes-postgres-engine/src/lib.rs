//! PostgreSQL embedded SQL extraction, schema catalog, and replay-safety engine.

#[doc(hidden)]
pub const TEST_INSTRUMENTATION_ENABLED: bool = cfg!(feature = "test-instrumentation");

pub mod catalog;
pub mod catalog_checks;
pub mod check_analysis;
pub mod collect;
mod deferred;
pub use deferred::Deferred;
use no_mistakes_rule_kernel::diagnostics;
pub mod embedded;
pub mod embedded_dml;
pub mod executed_source;
pub mod executor_detachment;
pub mod executor_types;
pub mod executor_warnings;
pub mod explain_write_rollback;
pub(crate) mod forwarding;
#[doc(hidden)]
pub mod fx {
    pub use no_mistakes_ts_facts::fx::*;
}
pub mod generated_replay;
pub mod hooks;
pub mod lock_inventory;
pub mod lock_reason;
pub mod lock_written_rows_only;
pub mod migration_history;
pub use migration_history::{HistoryCache, HistoryGap};
pub mod no_mutable_sql_registry;
pub mod no_offset;
pub mod no_test_state_mutation;
pub mod on_conflict;
pub mod options;
pub mod prepared;
pub mod profiles;
pub mod query_annotation;
pub mod rule_options;
pub mod sql_cross_file_prepared;
pub mod sql_identifier_syntax;
pub mod sql_shape_policy;
pub mod sql_statement_policy;
pub mod statements;
pub mod template_relations;
#[cfg(test)]
pub(crate) mod test_support;
pub mod types;
pub mod unanalyzable_schema;
pub mod unmatched_executors;
pub mod verdict;
pub mod view_bounds;

pub use catalog::{
    canonical_key, catalog_finding, expression_matches, mark_used, order_prefix_matches,
    parse_postgres_expression, require_catalog_path, AllowEntry, AllowList, CanonicalIndex,
    CanonicalOrderKey, CatalogCheck, CatalogColumn, CatalogCoverage, CatalogEnum,
    CatalogForeignKey, CatalogFunction, CatalogIndexInfo, CatalogIndexKey, CatalogObjectRef,
    CatalogPolicyDetails, CatalogRowSecurity, CatalogTable, CatalogTrigger, CatalogUnique,
    CatalogView, GeneratedKind, PartitionKey, PartitionKeyElement, PartitionStrategy,
    PolicyCommand, RelationKind, ResolvedArbiter, SchemaCatalog, SkippedCatalogObjects,
    TriggerColumnWrite, TriggerEvent, TriggerTiming,
};
pub use embedded::{
    executed_query_text, executor_bindings, extract_embedded_sql_from_program,
    extract_embedded_sql_from_source, is_database_call, sql_text,
    summarize_undeclared_executor_types, EmbeddedSqlCall, EmbeddedSqlFileFacts,
    EmbeddedSqlFragment, EmbeddedSqlIdentifierOrigin, EmbeddedSqlIdentifierOriginKind,
    EmbeddedSqlKind, EmbeddedSqlOptions, EmbeddedSqlReceiverEvidence, EmbeddedSqlSourcePosition,
    EmbeddedSqlSyntaxNames, EmbeddedSqlVariant, RustSqlExecution, SqlByteOrigins,
    SqlIdentifierAssertion, TrustedSqlTag, UndeclaredExecutorType, UndeclaredExecutorTypeSummary,
    MAX_EMBEDDED_SQL_VARIANTS, MAX_FROZEN_OBJECT_SQL_VARIANTS,
};
pub use no_mistakes_postgres_sql::{
    parse_postgres_sql, CategoryCoverage, OpaqueSchemaStatement, PostgresParseError,
    RelationCoverage, SchemaCheckConstraint, SchemaColumn, SchemaCoverageCategory,
    SchemaForeignKey, SchemaGeneratedKind, SchemaIdentityKind, SchemaIndex, SchemaIndexKey,
    SchemaPrimaryKey, SchemaProvenance, SchemaRelation, SchemaRelationKind, SchemaSequence,
    SchemaState, SchemaUniqueConstraint, SqlQualifiedName, SqlSchemaEvent, SqlSchemaEventKind,
};
pub use on_conflict::{judge_file, Catalog as IdempotentCatalog, ConstraintReplays};
pub use options::ExecutorOption;
pub use statements::{
    extract_sql_statement_facts, extract_sql_statement_facts_for_embedded_call,
    has_top_level_not_exists_in, insert_keyword_count, mask_quoted_sql, SqlAssignmentFact,
    SqlBareRead, SqlBareTable, SqlBoundFact, SqlBoundInputMode, SqlBoundItem, SqlBoundItemKind,
    SqlBoundKind, SqlBoundOutput, SqlBoundPin, SqlBoundQuery, SqlColumnClause, SqlColumnUseFact,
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
    SqlBranchJudgment, SqlEvidenceKind, SqlObligationVerdict, SqlResidualReason,
    SqlRuleApplication, SqlVerdictStatus,
};
