use super::{options, ScopeVisitor};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression};
use std::ops::Range;

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn invalidate_argument_receivers(
        &mut self,
        confirmed: Range<usize>,
        pending: Range<usize>,
        imported: Range<usize>,
        ended_before: usize,
    ) {
        let ended = &self.transaction_options.helper_ended_transactions[ended_before..];
        if ended.is_empty() {
            return;
        }
        for call in self.calls[confirmed]
            .iter_mut()
            .chain(
                self.pending_calls[pending]
                    .iter_mut()
                    .map(|item| &mut item.call),
            )
            .chain(
                self.imported_lock_helpers[imported]
                    .iter_mut()
                    .map(|item| &mut item.call),
            )
        {
            if call
                .transaction_id
                .and_then(super::source_identity)
                .is_some_and(|id| ended.contains(&id))
            {
                call.forget_transaction();
            }
        }
    }
}

pub(in crate::embedded::walk) fn note_method_boundary_read(
    visitor: &ScopeVisitor<'_>,
    call: &CallExpression<'_>,
) {
    if !visitor.executor_options.track_transaction_helpers {
        return;
    }
    if let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) {
        if matches!(member.property.name.as_str(), "commit" | "rollback") {
            if let Expression::Identifier(id) = unwrap_ts_wrappers(&member.object) {
                visitor
                    .transaction_options
                    .caller_transaction_reads
                    .borrow_mut()
                    .insert(id.span.start);
            }
        }
    }
}

pub(in crate::embedded::walk) fn end_boundary(
    visitor: &mut ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    before: (usize, usize),
    after: (usize, usize),
) -> Option<std::num::NonZeroU32> {
    if visitor.executor_options.track_transaction_helpers {
        let owner = visitor
            .member_query_proof
            .function_ids
            .last()
            .copied()
            .unwrap_or(0);
        if visitor.exited_functions.contains(&owner) {
            return None;
        }
    }
    let (receiver, method_end) = match unwrap_ts_wrappers(&call.callee) {
        Expression::StaticMemberExpression(member) => (
            &member.object,
            matches!(member.property.name.as_str(), "commit" | "rollback"),
        ),
        Expression::Identifier(_) if visitor.executor_options.track_transaction_helpers => {
            (&call.callee, false)
        }
        _ => return None,
    };
    let Expression::Identifier(id) = unwrap_ts_wrappers(receiver) else {
        return None;
    };
    let sql_end = visitor.calls[before.0..after.0].iter().any(|fact| {
        if visitor.executor_options.track_transaction_helpers {
            return sql_ends_transaction(fact);
        }
        fact.sql_text.as_deref().is_some_and(|sql| {
            matches!(
                sql.trim()
                    .trim_end_matches(';')
                    .trim()
                    .to_ascii_uppercase()
                    .as_str(),
                "COMMIT" | "ROLLBACK" | "END" | "ABORT"
            )
        })
    });
    let pending_boundary = visitor.pending_calls[before.1..after.1]
        .iter()
        .find_map(|pending| {
            let fact = &pending.call;
            (fact.executor_transaction_known && sql_ends_transaction(fact))
                .then(|| fact.transaction_id.and_then(super::source_identity))
                .flatten()
        });
    if let Some(identity) = pending_boundary {
        visitor.transaction_options.mutated.insert(identity);
        super::super::transaction_flow::note_boundary(visitor, call, true);
        return Some(identity);
    }
    super::super::transaction_flow::note_boundary(visitor, call, method_end || sql_end);
    if (method_end || sql_end) && visitor.executor_options.track_transaction_helpers {
        if let Some(identity) = options::end_alias(visitor, id, call) {
            return identity;
        }
    }
    if (method_end || sql_end) && visitor.scoped.transactions.contains_key(id.name.as_str()) {
        let identity = visitor
            .scopes
            .iter_mut()
            .rev()
            .find_map(|scope| scope.get_mut(id.name.as_str()))
            .and_then(|binding| binding.value_identity.take());
        super::super::transaction_flow::complete_boundary(visitor, call, identity);
        return identity;
    }
    None
}

fn sql_ends_transaction(fact: &crate::embedded::EmbeddedSqlCall) -> bool {
    use super::super::lock_helpers::may_end_transaction;
    fact.sql_text.as_deref().is_some_and(may_end_transaction)
        || fact
            .variants
            .iter()
            .any(|variant| may_end_transaction(&variant.sql_text))
}
