//! Executor-helper summaries and call-site records for `postgres-lock-inventory`.
//!
//! Unlike `lock_helpers` (which enforces strict unconditional ordering and exact
//! parameter bindings for `postgres-lock-written-rows-only`), lock inventory
//! only needs the static SQL statements a helper runs with a passed executor
//! argument (by position or via an options-object property), and the path
//! to each use whose SQL cannot be resolved.

impl HelperCallee {
    pub fn library(&self, names: &crate::fx::FxHashSet<String>) -> bool {
        match self {
            Self::Name(name) | Self::Member(name, _) => names.contains(name),
            Self::LocalFn(_)
            | Self::Imported(..)
            | Self::CollectionMethod(..)
            | Self::Statement(_) => false,
        }
    }
}

mod body;
mod body_alias;
mod body_calls;
mod body_copy;
mod body_dropped;
mod body_expr;
mod body_holder;
mod body_library;
mod body_options;
mod body_options_build;
mod body_options_spread;
mod body_proof;
mod body_scan;
mod body_spread;
mod body_stmts;
mod body_unread;
mod collect;
mod guards;
mod identity;
mod invocation;
mod invocation_callee;
mod library_built;
mod library_callback;
mod library_copy;
mod library_sql;
mod library_statements;
mod model;
mod model_slot;
mod object_changes;
mod opened;
mod opened_callbacks;
mod opened_calls;
mod opened_derived;
mod opened_sql;
mod release;
mod sql_class;
mod sql_concat;
mod sql_scan;
mod sql_summary;
mod sql_text;
mod value_uses;
mod value_uses_hoist;
mod value_uses_prescan;
mod value_uses_scan;

pub use body_copy::ModuleObjects;
pub(in crate::embedded::walk) use body_options_build::unwrap_empty_object_fallback;
pub(in crate::embedded::walk) use collect::collect;
pub use model::{EffectResolution, ExecutorOrigin, ExecutorSlot, HelperCallee, InventoryEffect};
pub use sql_summary::{NameRef, SqlNames, SqlSummary};

use crate::embedded::{EmbeddedSqlCall, EmbeddedSqlKind};
use crate::fx::{FxHashMap, FxHashSet};
use std::path::PathBuf;

pub fn downgrade_call_to_dynamic(call: &mut EmbeddedSqlCall) {
    call.kind = EmbeddedSqlKind::Dynamic;
    call.sql_text = None;
    call.variants.clear();
    call.sql_source_positions.clear();
    call.recovered_placeholder_positions.clear();
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeferredMemberDowngrade {
    pub call_span: (u32, u32),
    pub escape_calls: Vec<(u32, u32)>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InventoryHelper {
    read_only_guard: bool,
    pub effects: Vec<InventoryEffect>,
    pub rest_param: Option<usize>,
    pub rest_uses: Vec<(u32, u32)>,
    pub reads_arguments: bool,
    pub alias: Option<HelperCallee>,
}

pub type GapPath = Vec<(PathBuf, (u32, u32))>;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InventoryHelpers {
    pub(in crate::embedded::walk) guard_candidates: FxHashMap<(u32, u32), HelperCallee>,
    pub top_level: FxHashMap<String, InventoryHelper>,
    pub scoped: FxHashMap<u32, InventoryHelper>,
    pub imports: FxHashMap<u32, HelperCallee>,
    pub library: FxHashSet<String>,
    pub library_statements: library_statements::LibraryStatements,
    pub sql_names: SqlNames,
    pub module_objects: ModuleObjects,
    pub object_changes: object_changes::ObjectChanges,
    /// Spans of the arguments that only hand over a value.
    pub value_uses: FxHashSet<(u32, u32)>,
    pub identity_stores: FxHashSet<(u32, u32)>,
    /// Top-level `const` bindings initialized to unshadowed `Map`/`WeakMap`/`Set`/`WeakSet`.
    pub collections: FxHashSet<String>,
    /// Keep the callee even when a transaction has no separate executor row.
    pub call_names: FxHashMap<(u32, u32), String>,
    /// Line of each followed call and of each other place of its gaps, by span.
    pub call_lines: FxHashMap<(u32, u32), u32>,
    pub queries: std::collections::BTreeMap<(u32, u32), EmbeddedSqlCall>,
    pub repeated: FxHashMap<(u32, u32), (u32, u32)>,
    pub gap_paths: Vec<GapPath>,
    /// Routes to SQL only `postgres-lock-reason` counts as unread.
    pub unread_paths: Vec<GapPath>,
    pub result_types: FxHashMap<(u32, u32), (u32, u32)>,
    pub covered_spans: FxHashSet<(u32, u32)>,
    pub deferred_member_calls: Vec<DeferredMemberDowngrade>,
    /// Slots of a call whose executor a later entry of the object may replace, with
    /// `true` when it does.
    pub left_slots: FxHashMap<((u32, u32), ExecutorSlot), bool>,
    /// Direct SQL calls inside destructured `{ query }` callbacks of transactions
    /// opened in this file.
    pub(in crate::embedded::walk) opened_destructured_sql: FxHashSet<(u32, u32)>,
    /// Destructured callback spans inside opened transactions, kept apart from
    /// `opened_sql` so single-identifier callbacks and library statements keep
    /// their own path.
    pub(in crate::embedded::walk) opened_destructured_cbs: Vec<(u32, u32)>,
    /// Library calls and callbacks whose SQL runs on a transaction opened in this
    /// file and is not recorded as an executor call.
    pub opened_sql: Vec<(u32, u32)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InventoryHelperInvocation {
    pub callee: Option<HelperCallee>,
    pub slot: Option<ExecutorSlot>,
    pub relative_owners: Vec<u32>,
    pub call: EmbeddedSqlCall,
    pub span: (u32, u32),
    /// Where a gap is reported when that is not the call, see `TrackedBinding`.
    pub gap: Option<(u32, u32)>,
    /// What the arguments can hold, apart from executors.
    pub sql: SqlSummary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InventoryHelperCall {
    pub call: EmbeddedSqlCall,
    /// Target file whose own `embedded.calls` already contains this SQL call.
    /// When that file is scanned by `postgres-lock-inventory`, the helper call
    /// site adds nothing so the lock or gap is listed only once.
    pub origin_file: Option<PathBuf>,
    /// File the helper's SQL is written in, also when no executor call there
    /// holds it (`origin_file` is `None`).
    pub sql_file: PathBuf,
    /// Span of the SQL call inside `sql_file`'s `inventory_helpers.queries`.
    pub sql_span: (u32, u32),
}
