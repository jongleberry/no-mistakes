use super::super::super::bindings::{callee_name, member_query_receiver, MEMBER_QUERY_OPT_IN};
use super::super::super::relative::PendingRelativeCall;
use super::super::super::{EmbeddedSqlCall, EmbeddedSqlKind, UnprovenMemberQuery};
use super::super::ScopeVisitor;
use super::executor_call;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression};
use oxc_span::GetSpan;

pub(in crate::embedded::walk) fn record_executor_call(
    visitor: &mut ScopeVisitor<'_>,
    call: &CallExpression<'_>,
) {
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
    if let Some(receiver) = member_query_receiver(call) {
        if !visitor.query_members {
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
                let recovered = executor_call(visitor, call, "query".to_string());
                let site = unproven_site(visitor, call, receiver, &recovered);
                visitor.unproven_member_queries.extend(site);
            }
            let sequence = visitor.next_seq;
            push_pending(visitor, call, "query", owners, Some(receiver));
            if visitor.next_seq != sequence {
                visitor.note_member_call(sequence, call, receiver);
            }
        }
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
    push_pending(visitor, call, ident.name.as_str(), owners, None);
}

fn unproven_site(
    visitor: &ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    receiver: &Expression<'_>,
    recovered: &EmbeddedSqlCall,
) -> Option<UnprovenMemberQuery> {
    UnprovenMemberQuery::from_call(
        call.span,
        receiver.span(),
        visitor.source,
        recovered,
        visitor.ratchet_member_sql,
        || {
            let mut alternatives = Vec::new();
            if let Some(text) = crate::embedded::member_query_text(call) {
                crate::embedded::query_text_alternatives(text, |branch| {
                    push_text_branch(visitor, branch, &mut alternatives);
                });
            }
            alternatives
        },
    )
}

fn push_text_branch(
    visitor: &ScopeVisitor<'_>,
    branch: &Expression<'_>,
    alternatives: &mut Vec<String>,
) {
    if let Expression::Identifier(ident) = unwrap_ts_wrappers(branch) {
        let Some(binding) = visitor.lookup(ident.name.as_str()) else {
            return;
        };
        if let Some(sql) = binding.sql {
            alternatives.push(crate::embedded::placeholders::publish_placeholders(sql));
            return;
        }
        let variants = if binding.kind == EmbeddedSqlKind::Composed
            && !visitor.append_crosses_function(ident.name.as_str())
        {
            super::executor::variants::publish(binding.variants, binding.kind)
        } else {
            super::executor::variants::argument(visitor, branch, binding.kind)
        };
        alternatives.extend(variants.into_iter().map(|variant| variant.sql_text));
    } else if let (Some(sql), _) = super::classify_init(branch, true, visitor) {
        alternatives.push(crate::embedded::placeholders::publish_placeholders(sql));
    }
}

fn push_pending(
    visitor: &mut ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    callee: &str,
    owners: Vec<u32>,
    receiver: Option<&Expression<'_>>,
) {
    if owners.is_empty() {
        return;
    }
    let seq = visitor.next_seq;
    visitor.next_seq += 1;
    visitor
        .pending_spans
        .insert(seq, (call.span.start, call.span.end));
    let mut recovered = executor_call(visitor, call, callee.to_string());
    super::super::transaction::annotate(visitor, call, &mut recovered, true);
    let fragments = visitor.collect_call_fragments(call, &recovered);
    if !fragments.is_empty() {
        visitor
            .call_fragment_state
            .call_fragments
            .insert((call.span.start, call.span.end), fragments);
    }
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

fn push_confirmed(
    visitor: &mut ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    callee: String,
) -> u32 {
    let seq = visitor.next_seq;
    visitor.next_seq += 1;
    if visitor.track_order {
        visitor.confirmed_order.push(seq);
    }
    let mut recovered = executor_call(visitor, call, callee);
    super::super::transaction::annotate(visitor, call, &mut recovered, false);
    let fragments = visitor.collect_call_fragments(call, &recovered);
    if !fragments.is_empty() {
        visitor
            .call_fragment_state
            .call_fragments
            .insert((call.span.start, call.span.end), fragments);
    }
    visitor.calls.push(recovered);
    visitor.call_spans.push((call.span.start, call.span.end));
    visitor.note_executor_call(call);
    seq
}
