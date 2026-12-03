//! Judge statement cardinality using prepared SQL facts and catalog evidence.
mod arrays;
pub mod column_bounds;
pub mod complete_sets;
pub mod evaluate;
pub mod view_bounds;

#[doc(hidden)]
pub use arrays::BUILTIN_SCALARS;

pub const RULE_ID: &str = "postgres-bounded-statements";

#[cfg(test)]
mod test_support;
