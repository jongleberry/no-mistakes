//! Exported error classes that no non-test source constructs or subclasses.
//!
//! An error class that is only ever tested with `instanceof` or narrowed with a
//! type guard is dead error handling: nothing can throw it. The rule reads the
//! prepared canonical call graph, so it follows aliases, barrels, namespace
//! imports, and `extends` chains without re-parsing.

mod analysis;
mod ancestry;
mod check;
pub(crate) mod config;
mod diagnostics;

pub const RULE_ID: &str = "unconstructed-error-class";

pub use check::{check_with_graph, validate_rule};

#[cfg(test)]
mod tests;
