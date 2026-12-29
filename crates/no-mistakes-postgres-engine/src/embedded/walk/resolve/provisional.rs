use super::super::super::bindings::{callee_name, member_query_receiver, MEMBER_QUERY_OPT_IN};
use super::super::super::relative::PendingRelativeCall;
use super::super::ScopeVisitor;
use super::executor_call;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression};

mod dynamic;
mod namespace;
mod typed;
mod unproven;
use dynamic::push_dynamic_confirmed;
pub(in crate::embedded::walk) use namespace::is_proven_namespace_executor;
use unproven::{record_unproven_member, unproven_site};

pub(in crate::embedded::walk) fn record_executor_call(
    visitor: &mut ScopeVisitor<'_>,
    call: &CallExpression<'_>,
) {
    if visitor.forwarded_inner_call(call) {
        visitor.push_forwarded_inner_obligation(call);
        return;
    }
    if let Some(name) = visitor.forwarded_function_name(call) {
        if let Some((sql_index, callee)) = visitor.forwarded_function_call(call) {
            let binds = visitor.forwarded_binds_index(&name);
            visitor
                .forwarded
                .sql_slots
                .insert((call.span.start, call.span.end), (sql_index, binds));
            push_confirmed_at(visitor, call, callee, sql_index);
        } else if let Some(callee) = visitor.rejected_forwarded_executor(call) {
            visitor.forwarded.sql_slots.insert(
                (call.span.start, call.span.end),
                (crate::forwarding::REJECTED_FORWARDED_SQL_SLOT, None),
            );
            push_dynamic_confirmed(visitor, call, callee);
        } else {
            visitor.reject_forwarded_function(&name);
        }
        return;
    }
    if visitor.has_query_capture(&call.callee)
        || visitor.executor_alias_callee(&call.callee)
        || visitor.is_transaction_candidate(&call.callee)
    {
        let span = oxc_span::GetSpan::span(&call.callee);
        push_confirmed(
            visitor,
            call,
            visitor.source[span.start as usize..span.end as usize].to_string(),
        );
        visitor.note_captured_call(call, &call.callee, false);
        return;
    }
    if let Some(choice) = visitor.executor_choice(&call.callee) {
        unproven::record_choice(visitor, call, choice);
        return;
    }
    if let Some(receiver) = member_query_receiver(call) {
        if !visitor.query_members {
            if visitor.ratchet_member_sql && visitor.executor_options.selects_executors() {
                record_unproven_member(visitor, call, receiver, true);
            }
            return;
        }
        // Member queries need every union arm. Callable executor bindings use
        // a different (nullable) contract and cannot establish this proof.
        if typed::record(visitor, call, receiver) {
            return;
        }
        let namespace = visitor.namespace_expression(receiver);
        let broad = visitor.bindings.contains(MEMBER_QUERY_OPT_IN);
        let uncertain = visitor.uncertain_detached_member(receiver);
        let transaction_member = visitor.query_binding
            && matches!(unwrap_ts_wrappers(receiver), Expression::Identifier(id)
                if super::super::transaction_flow::scoped_transaction(visitor, id.name.as_str(), call.span.start).is_some());
        if broad
            || transaction_member
            || visitor.is_transaction_candidate(receiver)
            || uncertain
            || (visitor.proven_executor(receiver) && (!namespace || visitor.query_binding))
        {
            let sequence = push_confirmed(visitor, call, "query".to_string());
            if uncertain {
                visitor.note_captured_call(call, receiver, true);
            } else if !broad {
                visitor.note_member_call(sequence, call, receiver);
            }
        } else {
            let owners = visitor.relative_executor_owners(receiver);
            if owners.is_empty() {
                record_unproven_member(visitor, call, receiver, false);
                if visitor.executor_options.read_namespace_executors
                    && visitor.query_binding
                    && !visitor.proven_executor(receiver)
                    && namespace::may_be_configured_namespace(visitor, receiver)
                {
                    namespace::record_unread_call(visitor, call);
                }
            }
            let sequence = visitor.next_seq;
            push_pending(visitor, call, "query", owners, Some(receiver));
            if visitor.next_seq != sequence {
                visitor.note_member_call(sequence, call, receiver);
            }
        }
        return;
    }
    if visitor.executor_options.read_namespace_executors
        && namespace::record_namespace_member_call(visitor, call)
    {
        return;
    }
    let member = unwrap_ts_wrappers(&call.callee).is_member_expression();
    if let Some(callee) = callee_name(call, visitor.bindings, visitor.scoped) {
        if !member
            && visitor.proven_executor(&call.callee)
            && !visitor.namespace_expression(&call.callee)
        {
            push_confirmed(visitor, call, callee);
        }
        return;
    }
    if member {
        return;
    }
    let Expression::Identifier(ident) = unwrap_ts_wrappers(&call.callee) else {
        return;
    };
    let owners = visitor.relative_executor_owners(&call.callee);
    let name = ident.name.as_str();
    if owners.is_empty() && visitor.pending_named_executor(name) {
        dynamic::defer_named(visitor, call, name);
        return;
    }
    push_pending(visitor, call, name, owners, None);
}

fn push_pending(
    visitor: &mut ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    callee: &str,
    owners: Vec<u32>,
    receiver: Option<&Expression<'_>>,
) {
    let requests = &visitor.member_query_proof.typed.requests;
    if owners.is_empty() && !requests.contains_key(&visitor.next_seq) {
        return;
    }
    let seq = visitor.next_seq;
    visitor.next_seq += 1;
    visitor
        .pending_spans
        .insert(seq, (call.span.start, call.span.end));
    let mut recovered = executor_call(visitor, call, callee.to_string());
    super::super::transaction::annotate(visitor, call, &mut recovered, true);
    visitor.record_query_text(call, &recovered, 0);
    if let Some(site) =
        receiver.and_then(|receiver| unproven_site(visitor, call, receiver, &recovered))
    {
        visitor.diagnostic_member_queries.insert(seq, site);
    }
    visitor.pending_calls.push(PendingRelativeCall {
        seq,
        owners,
        call: recovered,
    });
    visitor.note_executor_call(call);
}

pub(in crate::embedded::walk) fn push_confirmed(
    visitor: &mut ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    callee: String,
) -> u32 {
    push_confirmed_at(visitor, call, callee, 0)
}

pub(in crate::embedded::walk) fn push_confirmed_at(
    visitor: &mut ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    callee: String,
    sql_index: usize,
) -> u32 {
    let seq = visitor.next_seq;
    visitor.next_seq += 1;
    if visitor.track_order {
        visitor.confirmed_order.push(seq);
    }
    let mut recovered = super::executor_call_at(visitor, call, callee, sql_index);
    super::super::transaction::annotate(visitor, call, &mut recovered, false);
    visitor.record_query_text(call, &recovered, sql_index);
    visitor.calls.push(recovered);
    visitor.note_confirmed_span((call.span.start, call.span.end));
    visitor.note_executor_call(call);
    seq
}
