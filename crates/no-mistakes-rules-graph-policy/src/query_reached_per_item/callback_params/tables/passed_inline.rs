//! Trace anonymous callbacks passed directly to built-in array iterators
//! (`plugins.map((p) => p[hook](id))`) back to the receiver array.
use super::bound::{argument_of, call_at, grown_by};
use super::changed::{extends_member, is_extended};
use super::judge::{judge_value, Origin};
use super::member::MemberMode;
use super::passed::{pick, Step};
use super::{Choices, TableScope};
use no_mistakes_core::codebase::dependencies::extract::{
    CallableId, ValueExpression, ValueProjection,
};
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;

pub(super) fn is_anonymous_callable(ts: &TsFileFacts, id: CallableId) -> bool {
    ts.callable_scope_ids.iter().any(|(found, scope)| {
        *found == id
            && scope
                .rsplit('/')
                .next()
                .is_some_and(|segment| segment.starts_with("<anonymous:"))
    })
}

pub(super) fn inline_iterator_source<'a>(
    scope: &TableScope<'_>,
    origin: Origin<'a>,
    owner: CallableId,
    index: usize,
) -> Option<&'a ValueExpression> {
    if index != 0 {
        return None;
    }
    for call in &origin.ts.value_flow.calls {
        let ValueExpression::Member(receiver, method) = &call.callee else {
            continue;
        };
        if !matches!(
            method.as_str(),
            "map" | "flatMap" | "forEach" | "filter" | "some" | "every" | "find" | "findIndex"
        ) {
            continue;
        }
        if !matches!(argument_of(origin, call, 0), Some(ValueExpression::Callable(id)) if *id == owner)
        {
            continue;
        }
        // A custom repository method with the same name can pass anything.
        if scope
            .graph
            .call_sites_in_file(origin.file)
            .iter()
            .any(|site| {
                site.offset == call.offset
                    && site.source_callee.as_ref() == call.source_callee
                    && site.target_nodes().next().is_some()
            })
        {
            return None;
        }
        return Some(
            origin
                .ts
                .table_calls
                .array_receivers
                .get(&(call.offset, call.end))
                .unwrap_or(receiver.as_ref()),
        );
    }
    None
}

pub(super) fn inline_iterator_param<'a>(
    scope: &TableScope<'_>,
    origin: Origin<'a>,
    name: &str,
    binding: usize,
) -> Option<(&'a ValueExpression, &'a [ValueProjection])> {
    let param = scope
        .file_index(origin)
        .parameter(origin.ts, binding, name)?;
    if !is_anonymous_callable(origin.ts, param.owner) {
        return None;
    }
    let receiver = inline_iterator_source(scope, origin, param.owner, param.index)?;
    Some((receiver, &param.projection))
}

pub(super) fn judge_defaults(
    scope: &TableScope<'_>,
    origin: Origin<'_>,
    projection: &[ValueProjection],
    steps: &[Step],
    mode: MemberMode,
    out: &mut Choices,
) {
    let own: Vec<_> = projection
        .iter()
        .map(|item| match item {
            ValueProjection::Member(key) | ValueProjection::Element(key) => {
                Some(Step::Key(key.clone()))
            }
            ValueProjection::Default(..) => None,
        })
        .collect();
    for (at, item) in projection.iter().enumerate() {
        let ValueProjection::Default(default, _) = item else {
            continue;
        };
        // `{ tasks = own }` is known here. It cannot be read less than the
        // argument that replaces it, so it is never unread.
        let later = own[at..].iter().flatten().chain(steps);
        let default = pick(default, &later.cloned().collect::<Vec<_>>());
        let unread = out.unread;
        judge_value(scope, origin, &default, mode, out);
        out.unread = unread;
    }
}

pub(super) fn note_local_writes(
    scope: &TableScope<'_>,
    origin: Origin<'_>,
    name: &str,
    binding: usize,
    steps: &[Step],
    mode: MemberMode,
    out: &mut Choices,
) {
    let picked_fn =
        !matches!(steps.first(), Some(Step::Key(_))) || mode != MemberMode::PickedObject;
    let path: Vec<Option<&str>> = steps
        .iter()
        .skip(1)
        .rev()
        .map(|step| match step {
            Step::Key(key) => Some(key.as_str()),
            Step::Any => None,
        })
        .collect();
    if picked_fn {
        if super::changed::is_binding_reassigned(origin.ts, name, binding)
            || is_extended(scope, origin, name, binding, &path)
        {
            out.unread = true;
        }
    } else if let Some(Step::Key(member)) = steps.first() {
        if extends_member(origin, name, binding, &path, member) {
            out.unread = true;
        }
    }
    match grown_by(scope, origin, name, binding) {
        None => out.unread |= picked_fn,
        Some(added) if !added.is_empty() => {
            let later: Vec<_> = steps[..steps.len().saturating_sub(1)]
                .iter()
                .rev()
                .cloned()
                .collect();
            let item_mode = if picked_fn {
                MemberMode::TableValue
            } else {
                MemberMode::PickedObject
            };
            for item in added {
                judge_value(scope, origin, &pick(item, &later), item_mode, out);
            }
        }
        Some(_) => {}
    }
}

/// The table behind `Object.entries(table)` and `table.entries()`.
pub(super) fn entries_of<'v>(
    scope: &TableScope<'_>,
    origin: Origin<'v>,
    list: &'v ValueExpression,
) -> &'v ValueExpression {
    let ValueExpression::Call(start, end) = list else {
        return list;
    };
    let Some(call) = call_at(scope, origin, *start, *end) else {
        return list;
    };
    match (&call.callee, call.arguments.first()) {
        (ValueExpression::Member(_, method), Some(table)) if method == "entries" => table,
        (ValueExpression::Member(table, method), None) if method == "entries" => table,
        _ => list,
    }
}
