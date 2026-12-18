use super::{push_confirmed, push_pending, record_unproven_member, ScopeVisitor};
use oxc_ast::ast::{CallExpression, Expression};
use std::cell::Cell;
use std::path::Path;

pub(super) fn record(
    visitor: &mut ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    receiver: &Expression<'_>,
) -> bool {
    if visitor.executor_options.executor_type_names.is_empty()
        || visitor.configured_module.is_empty()
    {
        return false;
    }
    let Some((start, path)) = visitor.parameter_path(receiver) else {
        return false;
    };
    let parameters = &visitor.scoped.parameters;
    let Some(request) = parameters.request(start, path) else {
        return false;
    };
    // A factory callback can independently establish executor ownership.
    if !request.requires_strict_proof()
        && (visitor.proven_executor(receiver) || visitor.is_transaction_candidate(receiver))
    {
        return false;
    }
    let external = Cell::new(false);
    let result = request.prove(
        Path::new(""),
        &parameters.module,
        &|_, _| {
            external.set(true);
            None
        },
        &|_| None,
    );
    // A local annotation cannot disprove independent factory provenance.
    // Imported annotations keep both proofs on the same pending call.
    if !external.get() && result.is_err() && visitor.relative_executor_proof(receiver).is_some() {
        return false;
    }
    // The diagnostic pass ran before this walk. A configured type on one
    // property or union arm alone cannot decide the whole receiver.
    if visitor
        .undeclared_executor_types
        .last()
        .is_some_and(|entry| {
            entry.configured_type && entry.span == (call.span.start, call.span.end)
        })
    {
        visitor.undeclared_executor_types.pop();
    }
    let sequence = visitor.next_seq;
    if external.get() {
        visitor
            .member_query_proof
            .typed
            .requests
            .insert(sequence, request);
        let owners = visitor.relative_executor_owners(receiver);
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
    visitor.note_member_call(sequence, call, receiver);
    true
}
