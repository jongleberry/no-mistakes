//! What a chosen value is when the call runs it.
//!
//! A function that the code names is judged as a call by that name would be. A
//! value that a call returns is unread, because it can run what the call received.
use super::super::super::config::{exempt, sink};
use super::super::super::NodeId;
use super::super::{local_callable_node, usable_ts};
use super::{foreign, named, read, Choices, TableScope};
use crate::codebase::dependencies::extract::{CallableId, ValueExpression};
use crate::codebase::ts_source::facts::TsFileFacts;
use std::path::Path;

const MAX_DEPTH: u8 = 8;

/// A value together with the file that wrote it.
#[derive(Clone, Copy)]
pub(super) struct Origin<'a> {
    pub file: &'a Path,
    pub ts: &'a TsFileFacts,
    pub depth: u8,
}

impl<'a> Origin<'a> {
    pub(super) fn deeper(self) -> Option<Self> {
        (self.depth < MAX_DEPTH).then_some(Self {
            depth: self.depth + 1,
            ..self
        })
    }

    pub(super) fn in_file(self, scope: &TableScope<'a>, file: &'a Path) -> Option<Self> {
        let ts = usable_ts(scope.facts, file)?;
        Self { file, ts, ..self }.deeper()
    }
}

pub(super) fn judge(scope: &TableScope<'_>, file: &Path, callee: &ValueExpression) -> Choices {
    let mut out = Choices::default();
    match usable_ts(scope.facts, file) {
        Some(ts) => judge_value(scope, Origin { file, ts, depth: 0 }, callee, &mut out),
        None => out.unread = true,
    }
    out.nodes.sort();
    out.nodes.dedup();
    out
}

pub(super) fn judge_value(
    scope: &TableScope<'_>,
    origin: Origin<'_>,
    value: &ValueExpression,
    out: &mut Choices,
) {
    match value {
        ValueExpression::Callable(id) => push_callable(scope, origin, *id, out),
        ValueExpression::Named {
            name,
            scope: binding,
            ..
        } => named::judge_named(scope, origin, name, *binding, out),
        ValueExpression::Member(table, key) => judge_member(scope, origin, table, key, out),
        ValueExpression::OpaqueMember(table) => match read::members(scope, origin, table) {
            Some(members) => {
                // A call through an empty table needs members from elsewhere.
                out.unread |= members.is_empty();
                for member in members {
                    judge_field(scope, member.origin, &member.key, &member.value, out);
                }
            }
            None => out.unread |= !foreign::judge_foreign(scope, origin, table, out),
        },
        ValueExpression::Default(left, right)
        | ValueExpression::Either(left, right)
        | ValueExpression::Nullish(left, right)
        | ValueExpression::ShortCircuit(_, left, right) => {
            judge_value(scope, origin, left, out);
            judge_value(scope, origin, right, out);
        }
        ValueExpression::Awaited(inner) => judge_value(scope, origin, inner, out),
        // None of these can be called, so no query runs.
        ValueExpression::Null
        | ValueExpression::Undefined
        | ValueExpression::Scalar(_)
        | ValueExpression::Object(..)
        | ValueExpression::OpenObject(..)
        | ValueExpression::Array(..) => {}
        ValueExpression::Call(..)
        | ValueExpression::Super(_)
        | ValueExpression::Derived(_)
        | ValueExpression::Unknown => out.unread = true,
    }
}

/// A member under its key. The key counts as the called name.
fn judge_field(
    scope: &TableScope<'_>,
    origin: Origin<'_>,
    key: &str,
    value: &ValueExpression,
    out: &mut Choices,
) {
    if exempt(scope.effect, key) {
        return;
    }
    let data = matches!(
        value,
        ValueExpression::Null
            | ValueExpression::Undefined
            | ValueExpression::Scalar(_)
            | ValueExpression::Object(..)
            | ValueExpression::OpenObject(..)
            | ValueExpression::Array(..)
    );
    if !data && sink(scope.effect, key).is_some() {
        out.sink.get_or_insert_with(|| key.to_string());
        return;
    }
    judge_value(scope, origin, value, out);
}

fn judge_member(
    scope: &TableScope<'_>,
    origin: Origin<'_>,
    table: &ValueExpression,
    key: &str,
    out: &mut Choices,
) {
    if exempt(scope.effect, key) {
        return;
    }
    if sink(scope.effect, key).is_some() {
        out.sink.get_or_insert_with(|| key.to_string());
        return;
    }
    if named::judge_import_member(scope, origin, table, key, out) {
        return;
    }
    // An object that cannot be read is quiet here, as `object.key(id)` is.
    for member in read::members(scope, origin, table).into_iter().flatten() {
        if member.key == key || member.key == read::ANY_KEY {
            judge_value(scope, member.origin, &member.value, out);
        }
    }
}

fn push_callable(scope: &TableScope<'_>, origin: Origin<'_>, id: CallableId, out: &mut Choices) {
    // Reading a getter runs it, and what it returns is not known here.
    if origin.ts.table_calls.getters.contains(&id) {
        out.unread = true;
        return;
    }
    match local_callable_node(origin.ts, origin.file, id) {
        Some(node) => push_node(scope, node, out),
        None => out.unread = true,
    }
}

pub(super) fn push_node(scope: &TableScope<'_>, node: NodeId, out: &mut Choices) {
    if scope.sinks.contains_node(&node) {
        let label = super::super::super::traces::node_label(&node);
        out.sink.get_or_insert(label);
    } else if scope.excluded.binary_search(&node).is_err() {
        out.nodes.push(node);
    }
}
