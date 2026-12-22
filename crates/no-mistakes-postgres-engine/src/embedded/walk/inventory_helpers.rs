//! Executor-helper summaries and call-site records for `postgres-lock-inventory`.
//!
//! Unlike `lock_helpers` (which enforces strict unconditional ordering and exact
//! parameter bindings for `postgres-lock-written-rows-only`), lock inventory
//! only needs the static SQL statements a helper runs with a passed executor
//! argument (by position or via an options-object property), or a single
//! unresolved entry when the helper or its SQL cannot be proven static.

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
    EffectResolution, ExecutorOrigin, ExecutorSlot, HelperCallee, InventoryEffect, InventoryHelper,
    InventoryHelperCall, InventoryHelperInvocation, InventoryHelpers,
};
