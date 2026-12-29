//! PostgreSQL rule evaluation over borrowed, request-scoped SQL facts.

fn replay_cause(file: &str, line: usize) -> String {
    format!(" because {file}:{line} may change the schema")
}

pub mod array_columns;
pub use no_mistakes_postgres_engine::Deferred;
pub mod bounded_statements;
pub mod catalog_counts;
pub mod column_check_constraints;
pub mod column_naming;
pub mod column_requires_trigger;
pub mod conflict_ordering;
pub mod constraint_validate;
pub mod duplicate_function_body;
pub mod explain_write_rollback;
pub mod explicit_columns;
pub mod finite_text_columns;
pub mod fk_index;
pub mod function_name;
pub mod generated_column_predicates;
pub mod grouping_not_aggregation;
pub mod held_client;
pub mod idempotent_insert;
pub mod identifier_length;
pub mod indexed_predicates;
pub mod json_relation_ids;
pub mod key_column_types;
pub mod lock_inventory;
pub mod lock_ordering;
pub mod lock_reason;
pub mod lock_written_rows_only;
pub mod materialized_view_shape;
pub use no_mistakes_postgres_engine::migration_history;
pub use no_mistakes_postgres_engine::{HistoryCache, HistoryGap};
pub mod native_sql_advice;
pub mod no_add_column;
pub mod no_duplicate_keyed_lookups;
pub mod no_generated_column_writes;
pub mod no_mutable_sql_registry;
pub mod no_offset;
pub mod no_test_state_mutation;
pub mod no_transformed_uuid_predicates;
pub mod no_unbounded_sql_identifier;
pub mod object_naming;
pub mod polymorphic_target;
pub mod redundant_index;
pub mod relational_storage;
mod relations;
pub use relations::names_relation;
pub mod require_fk_on_delete;
pub mod require_named_constraints;
pub mod require_query_annotation;
pub mod required_comments;
pub mod required_predicates;
pub mod simple_schema_rule;
pub mod sql_cross_file;
pub mod sql_fragment_escape;
pub mod sql_glob_rules;
pub mod sql_shape_policy;
pub mod sql_statement_policy;
pub mod status_with_lifecycle_timestamps;
pub mod table_shape;
pub mod unanalyzable_schema;
pub mod undeclared_executors;
pub mod unmatched_executors;
mod unread;
