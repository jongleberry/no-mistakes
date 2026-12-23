//! All integration tests of this crate, linked in one harness.

// The harness belongs to the crate root, which the test-correspondence rule reads from this import.
use no_mistakes_postgres_rules as _;

#[path = "../array_columns.rs"]
mod array_columns;
#[path = "../bounded_statement_evaluation.rs"]
mod bounded_statement_evaluation;
#[path = "../column_check_constraints.rs"]
mod column_check_constraints;
#[path = "../column_naming.rs"]
mod column_naming;
#[path = "../column_requires_trigger.rs"]
mod column_requires_trigger;
#[path = "../duplicate_function_body.rs"]
mod duplicate_function_body;
#[path = "../evaluation.rs"]
mod evaluation;
#[path = "../finite_text_columns.rs"]
mod finite_text_columns;
#[path = "../fk_index.rs"]
mod fk_index;
#[path = "../identifier_length.rs"]
mod identifier_length;
#[path = "../key_column_types.rs"]
mod key_column_types;
#[path = "../materialized_view_shape.rs"]
mod materialized_view_shape;
#[path = "../no_add_column.rs"]
mod no_add_column;
#[path = "../polymorphic_target.rs"]
mod polymorphic_target;
#[path = "../redundant_index.rs"]
mod redundant_index;
#[path = "../redundant_index_catalog.rs"]
mod redundant_index_catalog;
#[path = "../redundant_index_twins.rs"]
mod redundant_index_twins;
#[path = "../relational_storage.rs"]
mod relational_storage;
#[path = "../required_comments.rs"]
mod required_comments;
#[path = "../status_with_lifecycle_timestamps.rs"]
mod status_with_lifecycle_timestamps;
#[path = "../table_shape_selectors.rs"]
mod table_shape_selectors;
