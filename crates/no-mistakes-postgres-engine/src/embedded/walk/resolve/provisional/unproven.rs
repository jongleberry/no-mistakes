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
            executor::variants::publish(binding.variants, binding.kind)
        } else {
            executor::variants::argument(visitor, branch, binding.kind)
        };
        alternatives.extend(variants.into_iter().map(|variant| variant.sql_text));
    } else if let (Some(sql), _) = classify_init(branch, true, visitor) {
        alternatives.push(crate::embedded::placeholders::publish_placeholders(sql));
    }
}
