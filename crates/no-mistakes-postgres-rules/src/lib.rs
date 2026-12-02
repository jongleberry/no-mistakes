//! PostgreSQL rule evaluation over borrowed, request-scoped SQL facts.

pub mod constraint_validate;
pub mod fk_index;
pub mod identifier_length;
pub mod no_add_column;
pub mod redundant_index;
pub mod require_fk_on_delete;
pub mod require_named_constraints;
