use super::super::{classify_init, executor, ScopeVisitor};
use super::executor_call;
use crate::embedded::{EmbeddedSqlCall, EmbeddedSqlKind, UnprovenMemberQuery};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression};
use oxc_span::GetSpan;

pub(super) fn record_unproven_member(
    visitor: &mut ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    receiver: &Expression<'_>,
    ratchet_only: bool,
) {
    let recovered = executor_call(visitor, call, "query".to_string());
    if let Some(mut site) = unproven_site(visitor, call, receiver, &recovered) {
        site.ratchet_only |= ratchet_only;
        visitor.unproven_member_queries.push(site);
    }
}

pub(super) fn unproven_site(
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
            } else if crate::embedded::uncertain_text(call) {
                return None;
            } else if visitor.head_calls_only {
                if let Some((sql, _)) = crate::embedded::first_call_argument(call)
                    .and_then(|arg| super::super::compose::composed_sql(arg, visitor))
                {
                    alternatives.push(crate::embedded::placeholders::publish_placeholders(sql));
                }
            }
            // A bare import placeholder, like absent text, leaves the query
            // uncertain. A recovered non-SQL literal can still be discarded.
            if alternatives.is_empty()
                && recovered
                    .sql_text
                    .as_deref()
                    .is_none_or(crate::embedded::helpers::sentinel::is_bare)
                && recovered.variants.is_empty()
                && matches!(
                    crate::embedded::first_call_argument(call).map(unwrap_ts_wrappers),
                    Some(Expression::Identifier(_) | Expression::CallExpression(_))
                )
            {
                return None;
            }
            Some(alternatives)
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
        }
        let variants = if binding.kind == EmbeddedSqlKind::Composed
            && !visitor.append_crosses_function(ident.name.as_str())
        {
            executor::variants::publish(binding.variants, binding.kind)
        } else {
            executor::variants::argument(visitor, branch, binding.kind)
        };
        alternatives.extend(variants.into_iter().map(|variant| variant.sql_text));
    } else {
        let (sql, kind) = classify_init(branch, true, visitor);
        if let Some(sql) = sql.or_else(|| {
            visitor
                .head_calls_only
                .then(|| super::super::compose::composed_sql(branch, visitor))
                .flatten()
                .map(|(sql, _)| sql)
        }) {
            alternatives.push(crate::embedded::placeholders::publish_placeholders(sql));
        }
        alternatives.extend(
            executor::variants::argument(visitor, branch, kind)
                .into_iter()
                .map(|variant| variant.sql_text),
        );
    }
}

pub(super) fn record_choice(
    visitor: &mut ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    choice: crate::embedded::receiver_types::Choice,
) {
    let span = call.callee.span();
    let name = visitor.source[span.start as usize..span.end as usize].to_owned();
    // Source-only extraction consumes confirmed calls without a project resolver.
    // Confirm local proofs now, then revoke them if a write reaches the lookup.
    // An intersection can succeed locally even though an imported member
    // might resolve to any. Defer whenever the proof consulted the resolver.
    let external = std::cell::Cell::new(false);
    if !choice.reads.is_empty()
        && choice.groups.is_empty()
        && choice.gap.is_none()
        && choice
            .request()
            .prove(
                std::path::Path::new(""),
                &visitor.scoped.parameters.module,
                &|_, _, _| {
                    external.set(true);
                    None
                },
                &|_| None,
            )
            .is_ok()
        && !external.get()
    {
        super::push_confirmed(visitor, call, name);
        let site = unproven_site(
            visitor,
            call,
            &call.callee,
            visitor.calls.last().expect("confirmed call"),
        );
        visitor.record_local_choice(choice, (call.span.start, call.span.end), site);
        return;
    }
    if !choice.groups.is_empty() || !choice.reads.is_empty() {
        if !choice.reads.is_empty() {
            visitor
                .member_query_proof
                .typed
                .requests
                .insert(visitor.next_seq, choice.request());
        }
        let owners = choice.groups.keys().flatten().copied().collect();
        visitor
            .member_query_proof
            .typed
            .choices
            .insert(visitor.next_seq, choice);
        super::push_pending(visitor, call, &name, owners, Some(&call.callee));
        if visitor.executor_options.read_namespace_executors {
            super::namespace::record_unread_call(visitor, call);
        }
        return;
    }
    let Some(reason) = choice.gap else {
        super::push_confirmed(visitor, call, name);
        return;
    };
    if visitor.executor_options.read_namespace_executors {
        super::namespace::record_unread_call(visitor, call);
    }
    let recovered = executor_call(visitor, call, name);
    if let Some(mut site) = unproven_site(visitor, call, &call.callee, &recovered) {
        site.reason = Some(reason.into());
        visitor.unproven_member_queries.push(site);
    }
}
