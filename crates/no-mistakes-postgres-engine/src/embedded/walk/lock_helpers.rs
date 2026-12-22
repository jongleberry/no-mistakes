use super::ScopeVisitor;
use crate::embedded::relative::PendingRelativeCall;
use crate::embedded::{EmbeddedSqlCall, EmbeddedSqlKind};
use crate::fx::{FxHashMap, FxHashSet};
use no_mistakes_ts_facts::syntax_helpers::{byte_offset_to_line, unwrap_ts_wrappers};
use oxc_ast::ast::{CallExpression, Expression};
use std::num::NonZeroU32;
mod applications;
pub(super) mod arguments;
mod collect;
mod escapes;
mod invocation;
mod option_query;
mod parameters;
mod query;
mod specialize;
mod summary;
pub(super) use collect::collect;
pub(super) use query::ends_standalone_transaction;
pub use summary::{ExecutorAccess, Invocation, Parameter, Summary};

#[derive(Clone)]
pub(super) struct Helper {
    declaration: Option<u32>,
    calls: Vec<summary::Query>,
}
pub(super) type LockHelpers = FxHashMap<String, Helper>;

impl<'a> ScopeVisitor<'a> {
    pub(super) fn proven_lock_helper(&self, call: &CallExpression<'_>) -> Option<&Helper> {
        if !self.executor_options.track_transaction_helpers {
            return None;
        }
        let Expression::Identifier(name) = unwrap_ts_wrappers(&call.callee) else {
            return None;
        };
        let helper = self.lock_helpers.get(name.name.as_str())?;
        let binding = self.binding(name.name.as_str());
        let owns_binding = match helper.declaration {
            Some(declaration) => {
                !self.shadowed_locally(name.name.as_str())
                    && declaration < call.span.start
                    && binding.and_then(|binding| binding.value_identity)
                        == super::transaction::source_identity(declaration)
            }
            None => binding.is_none(),
        };
        if (!helper.calls.is_empty() && !self.awaited_lock_helper_calls.contains(&call.span.start))
            || helper.calls.iter().any(|query| {
                if query.option_property.is_some() {
                    return false;
                }
                !query.access.accepts(
                    call.arguments
                        .get(query.executor)
                        .and_then(|argument| argument.as_expression())
                        .and_then(|value| self.lock_helper_access(value)),
                )
            })
            || !owns_binding
            || call.optional
            || call
                .arguments
                .iter()
                .any(|argument| argument.as_expression().is_none())
        {
            return None;
        }
        Some(helper)
    }

    pub(super) fn record_lock_helper_call(
        &mut self,
        call: &CallExpression<'a>,
        binds: &mut arguments::ProjectedBinds,
    ) -> FxHashSet<NonZeroU32> {
        let mut ended_transactions = FxHashSet::default();
        if !self.executor_options.track_transaction_helpers {
            return ended_transactions;
        }
        if self.executor_options.inventory_executor_helpers {
            self.record_inventory_helper_call(call);
            return ended_transactions;
        }
        let Expression::Identifier(name) = unwrap_ts_wrappers(&call.callee) else {
            return ended_transactions;
        };
        if self.proven_executor(&call.callee) {
            return ended_transactions;
        }
        let Some(helper) = self.proven_lock_helper(call).cloned() else {
            self.record_unknown_lock_helper(call, name.name.as_str());
            return ended_transactions;
        };
        for query in helper.calls {
            let enabled = specialize::enabled(call, &query);
            if enabled == Some(false) {
                self.lock_helper_applications.entry(query.span).or_default();
                continue;
            }
            let mut fact = EmbeddedSqlCall::default();
            let (owners, deferred) = specialize::annotate(self, call, &query, &mut fact);
            let owners = owners.to_vec();
            let from_transaction_caller = fact.transaction_id.is_some() && enabled.is_some();
            if deferred {
                fact.forget_transaction();
            }
            if let Some(identity) = fact
                .transaction_id
                .and_then(super::transaction::source_identity)
            {
                if ended_transactions.contains(&identity) {
                    fact.forget_transaction();
                } else if query.ends_transaction && fact.executor_transaction_known {
                    ended_transactions.insert(identity);
                }
            }
            if enabled.is_none() {
                fact.forget_transaction();
            }
            fact.sql_text = Some(query.sql.clone());
            fact.kind = EmbeddedSqlKind::Inline;
            fact.lock_scope_analysis = true;
            fact.track_share_lock_writes = self.executor_options.track_share_lock_writes;
            super::transaction::annotate_execution_location(
                self,
                call,
                &mut fact,
                super::transaction::execution_scope(self),
            );
            fact.line = byte_offset_to_line(self.source, call.span.start as usize);
            fact.callee = name.name.to_string();
            fact.execution_unconditional = self.helper_execution_unconditional();
            fact.execution_awaited = true;
            fact.execution_loop = self.execution_loop;
            fact.lock_helper = Some(Box::new((name.name.to_string(), query.line)));
            fact.local_lock_helper_offset = Some(query.span.0);
            let receiver = query
                .option_property
                .is_none()
                .then(|| {
                    call.arguments
                        .get(query.executor)
                        .and_then(|argument| argument.as_expression())
                        .and_then(|expression| arguments::receiver_identity(self, expression))
                        .map(|identity| (query.executor, identity))
                })
                .flatten();
            if !owners.is_empty() {
                binds
                    .pending
                    .push((self.pending_calls.len(), query.parameters, receiver));
                let seq = self.next_seq;
                self.pending_calls.push(PendingRelativeCall {
                    seq,
                    owners,
                    call: fact,
                });
                self.pending_spans
                    .insert(seq, (call.span.start, call.span.end));
                self.next_seq += 1;
                continue;
            }
            self.lock_helper_applications
                .entry(query.span)
                .or_default()
                .push((self.calls.len(), from_transaction_caller));
            binds
                .confirmed
                .push((self.calls.len(), query.parameters, receiver));
            self.calls.push(fact);
            self.call_spans.push((call.span.start, call.span.end));
            if self.track_order {
                self.confirmed_order.push(self.next_seq);
            }
            self.next_seq += 1;
        }
        ended_transactions
    }
}

impl ScopeVisitor<'_> {
    pub(super) fn lock_helper_summaries(&mut self) -> FxHashMap<String, Summary> {
        #[cfg(feature = "test-instrumentation")]
        {
            self.lock_summary_passes += 1;
        }
        summary::summaries(&self.lock_helpers, self.source)
    }
}
