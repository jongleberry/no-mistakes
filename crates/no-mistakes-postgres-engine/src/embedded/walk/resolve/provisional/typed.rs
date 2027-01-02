use super::{push_confirmed, push_pending, record_unproven_member, ScopeVisitor};
use oxc_ast::ast::{CallExpression, Expression};
use std::cell::Cell;
use std::path::Path;

pub(super) fn record(
    visitor: &mut ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    receiver: &Expression<'_>,
) -> bool {
    if visitor.opaque_parameter(receiver) {
        discard_type_diagnostic(visitor, call);
        push_confirmed(visitor, call, "query".into());
        visitor.note_captured_call(call, receiver, true);
        return true;
    }
    if visitor.executor_options.executor_type_names.is_empty()
        || visitor.configured_module.is_empty()
    {
        return false;
    }
    let parameters = &visitor.scoped.parameters;
    let Some((start, path, mut request)) = visitor
        .parameter_path(receiver)
        .and_then(|(start, path)| Some((start, path.clone(), parameters.request(start, path)?)))
        .or_else(|| {
            parameters.direct(receiver, |name| {
                visitor
                    .binding(name)
                    .and_then(|b| b.value_identity)
                    .is_some()
            })
        })
    else {
        return false;
    };
    request.allow_absent();
    let callback = path
        .is_empty()
        .then(|| visitor.scoped.callback_owners.get(&start))
        .flatten();
    // A factory callback can independently establish executor ownership.
    if callback.is_some_and(Vec::is_empty)
        || (!request.requires_strict_proof()
            && (visitor.proven_executor(receiver) || visitor.is_transaction_candidate(receiver)))
    {
        return false;
    }
    let external = Cell::new(false);
    let result = request.prove(
        Path::new(""),
        &parameters.module,
        &|_, _, _| {
            external.set(true);
            None
        },
        &|_| None,
    );
    // A callable's provisional binding can come from just one union arm.
    // Only an independent factory can prove such a receiver without all arms.
    let owners = if request.requires_strict_proof() {
        callback.cloned().unwrap_or_default()
    } else {
        visitor.relative_executor_owners(receiver)
    };
    // The diagnostic pass ran before this walk. A configured type on one
    // property or union arm alone cannot decide the whole receiver.
    discard_type_diagnostic(visitor, call);
    let sequence = visitor.next_seq;
    if external.get() || (result.is_err() && !owners.is_empty()) {
        if external.get() {
            visitor
                .member_query_proof
                .typed
                .requests
                .insert(sequence, request);
        }
        push_pending(visitor, call, "query", owners, Some(receiver));
    } else if let Err(reason) = result {
        let index = visitor.unproven_member_queries.len();
        record_unproven_member(visitor, call, receiver, false);
        if let Some(site) = visitor.unproven_member_queries.get_mut(index) {
            site.reason = Some(reason);
        }
        return true;
    } else {
        push_confirmed(visitor, call, "query".into());
    }
    if !path.is_empty() {
        let site = if visitor.pending_spans.contains_key(&sequence) {
            None
        } else {
            visitor
                .calls
                .last()
                .and_then(|recovered| super::unproven_site(visitor, call, receiver, recovered))
        };
        visitor.note_parameter_call(
            start,
            path,
            sequence,
            (call.span.start, call.span.end),
            site,
        );
    }
    visitor.note_member_call(sequence, call, receiver);
    true
}

fn discard_type_diagnostic(visitor: &mut ScopeVisitor<'_>, call: &CallExpression<'_>) {
    if visitor
        .undeclared_executor_types
        .last()
        .is_some_and(|entry| {
            entry.configured_type && entry.span == (call.span.start, call.span.end)
        })
    {
        visitor.undeclared_executor_types.pop();
    }
}
