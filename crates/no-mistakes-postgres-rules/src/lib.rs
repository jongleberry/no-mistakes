//! PostgreSQL rule evaluation over borrowed, request-scoped SQL facts.

pub mod array_columns;
pub mod bounded_statements;
pub mod column_check_constraints;
pub mod column_naming;
pub mod constraint_validate;
pub mod duplicate_function_body;
pub mod explicit_columns;
pub mod finite_text_columns;
pub mod fk_index;
pub mod function_name;
pub mod grouping_not_aggregation;
pub mod held_client;
pub mod identifier_length;
pub mod key_column_types;
pub mod lock_written_rows_only;
pub mod materialized_view_shape;
pub mod no_add_column;
pub mod object_naming;
pub mod polymorphic_target;
pub mod redundant_index;
pub mod relational_storage;
pub mod require_fk_on_delete;
pub mod require_named_constraints;
pub mod required_comments;
pub mod status_with_lifecycle_timestamps;
pub mod table_shape;
