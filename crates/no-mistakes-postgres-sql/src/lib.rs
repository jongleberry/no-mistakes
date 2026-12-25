//! PostgreSQL SQL parsing, statement facts, and identifier extraction.

#[doc(hidden)]
pub mod erased_visit;
#[doc(hidden)]
pub mod erased_visit_capture;
#[doc(hidden)]
pub mod erased_visit_fn;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod erased_visit_fn_tests;
#[doc(hidden)]
pub mod erased_visit_mut;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod erased_visit_tests;
mod fx;
#[cfg(test)]
pub(crate) mod test_support;

pub mod access;
pub mod annotation;
pub mod bound_expr;
pub mod catalog_hooks;
pub mod conflict;
pub mod dml;
pub mod expression_index;
pub mod function_calls;
pub mod idents;
pub mod lock_inventory;
pub mod locking;
pub mod migration;
pub mod migration_order;
#[doc(hidden)]
pub mod npgsql_parameters;
pub mod numeric_literal;
pub mod offset;
pub mod order;
mod output_label;
pub mod parse;
pub mod predicate_normalization;
pub mod raw_sql_literal;
pub mod required_column;
pub mod rollback_sections;
mod routine_syntax;
pub mod schema;
pub mod schema_state;
mod select_ast;
pub mod source;
pub mod sql_include_policy;
pub mod sql_names;
pub mod star_projection;
pub mod statement_facts;
pub mod statement_start;
pub mod statements;
pub mod template_relations;
pub mod types;

pub use access::{classify_sql_access, direct_write_kind, SqlAccess};
pub use annotation::{leading_query_annotation, sql_requires_query_annotation};
pub use bound_expr::canonical_bound_expr;
pub use catalog_hooks::{
    CatalogLifecycleLookup, CatalogTriggerWrite, SearchPathResolution, TriggerEvent,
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
pub use function_calls::{SqlFunctionCallFact, SqlFunctionClause};
pub use locking::{
    extract_locking_select_metadata, extract_locking_select_metadata_with_placeholders,
    JoinEquality, LockingSelectMetadata,
};
pub use migration::extract_migration_facts;
pub use offset::{
    sql_file_offset_uses, sql_has_offset_clause, sql_offset_uses, OffsetUse, SqlOffsetFact,
};
pub use order::{canonical_order_keys, order_by_ascending, CanonicalOrderKey};
#[doc(hidden)]
pub use output_label::implicit_output_label;
pub use parse::{
    parse_postgres_expression, parse_postgres_sql, separate_trailing_sign_operators,
    PostgresParseError,
};
pub use raw_sql_literal::text_parses_as_sql_statements;
pub use schema::extract_create_table_metadata;
#[doc(hidden)]
pub use schema_state::may_name_generated_array;
pub use schema_state::{
    CategoryCoverage, OpaqueSchemaStatement, RelationCoverage, RemovedConstraint,
    SchemaCheckConstraint, SchemaColumn, SchemaCoverageCategory, SchemaEnum, SchemaForeignKey,
    SchemaFunction, SchemaFunctionKey, SchemaGeneratedKind, SchemaIdentityKind, SchemaIndex,
    SchemaIndexKey, SchemaPolicy, SchemaPolicyCommand, SchemaPrimaryKey, SchemaProvenance,
    SchemaRelation, SchemaRelationKind, SchemaSequence, SchemaState, SchemaTrigger,
    SchemaTriggerMode, SchemaUniqueConstraint, SchemaView, SqlQualifiedName,
    SqlSchemaConstraintDef, SqlSchemaEvent, SqlSchemaEventKind, SqlSchemaRenameIndex,
    SqlSchemaTableMutation,
};
pub use source::*;
pub use sql_names::decoded_parts;
pub use statement_facts::SqlLifecycleFacts;
#[doc(hidden)]
pub use statement_facts::{
    SqlInnerScopePredicateFact, SqlLifecycleBatch, SqlLifecycleStep, SqlNullColumn, SqlViewReads,
};
pub use statements::{
    extract_sql_statement_facts, has_top_level_not_exists_in, insert_keyword_count,
    mask_quoted_sql, SqlAssignmentFact, SqlBarePinCandidate, SqlBareRead, SqlBareTable,
    SqlBoundFact, SqlBoundInputMode,
    SqlBoundItem, SqlBoundItemKind, SqlBoundKind, SqlBoundOutput, SqlBoundPin, SqlBoundQuery,
    SqlColumnClause, SqlColumnUseFact, SqlConflictArbiter, SqlConflictWhereProof, SqlConjunctFact,
    SqlCountExistenceFact, SqlCursorBound, SqlExistsSetOpFact, SqlInsertFact, SqlLimitFact,
    SqlLimitValue, SqlOnConflictAction, SqlOnConflictFact, SqlPinSource, SqlQualifiedRead,
    SqlQualifiedScope, SqlRangeSweepFact, SqlRelationPredicateFact, SqlScalarReads, SqlSelectFact,
    SqlStatementFileFacts, SqlSweepFact, SqlTriggerEvent, SqlTriggerFact, SqlTriggerPeriod,
    SqlValueForm, SqlWriteColumns, SqlWriteFact,
};
pub use types::{
    PostgresFactError, PostgresSchemaOptions, SqlAddColumnMetadata, SqlColumnMetadata,
    SqlCreateIndexMetadata, SqlCreateTableMetadata, SqlDeclaredIdentifier, SqlDropIndexMetadata,
    SqlForeignKeyMetadata, SqlIndexParam, SqlNamedConstraint, SqlSchemaFileFacts, SqlSettingUse,
    SqlStatementKind, SqlTableSchemaEvent, SqlUnanalyzableStatement, SqlUnnamedConstraint,
    SqlUnreadColumnScope,
};
#[doc(hidden)]
pub use types::{SqlComplexQuery, SqlPolicyClause, SqlPolicyClauseUse, SqlQueryComplexity};

#[doc(hidden)]
pub mod usage;
