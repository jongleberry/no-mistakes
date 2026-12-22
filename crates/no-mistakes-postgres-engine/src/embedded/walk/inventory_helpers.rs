//! Executor-helper summaries and call-site records for `postgres-lock-inventory`.
//!
//! Unlike `lock_helpers` (which enforces strict unconditional ordering and exact
//! parameter bindings for `postgres-lock-written-rows-only`), lock inventory
//! only needs the static SQL statements a helper runs with a passed executor
//! argument (by position or via an options-object property), and the path
//! to each use whose SQL cannot be resolved.

mod body;
mod body_alias;
mod body_calls;
mod body_expr;
mod body_options;
mod body_stmts;
mod collect;
mod invocation;
mod model;
mod sql_literal;

pub(in crate::embedded::walk) use collect::collect;
pub use model::{
    EffectResolution, ExecutorOrigin, ExecutorSlot, GapPath, HelperCallee, InventoryEffect,
    InventoryHelper, InventoryHelperCall, InventoryHelperInvocation, InventoryHelpers,
};
