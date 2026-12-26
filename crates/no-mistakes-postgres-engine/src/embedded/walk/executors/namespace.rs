use super::ScopeVisitor;
use crate::embedded::receiver_types::Choice;
use crate::fx::FxHashMap;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression};
use std::collections::HashMap;
mod aggregate;
mod arguments;
mod captures;
mod identity;
mod parameter;
mod proof;
mod revoke;
pub(in crate::embedded::walk) use identity::Origin;

#[derive(Clone)]
pub(in crate::embedded::walk) struct MemberCall {
    pub(in crate::embedded::walk) sequence: u32,
    pub(super) span: (u32, u32),
    pub(super) origins: Vec<Origin>,
    pub(super) owner: u32,
    pub(super) event: u32,
    retain_literal_on_escape: bool,
}

#[derive(Clone, Copy)]
pub(super) struct Escape {
    pub(super) owner: u32,
    pub(super) event: u32,
    pub(super) in_loop: bool,
    pub(super) kind: EscapeKind,
    pub(super) call_span: Option<(u32, u32)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum EscapeKind {
    Passed,
    Exposed,
    MemberWrite,
}

#[derive(Default)]
pub(crate) struct MemberQueryProof {
    pub(in crate::embedded::walk) immutable_choice: bool,
    pub(in crate::embedded::walk) choices: FxHashMap<u32, FxHashMap<String, Choice>>,
    pub(in crate::embedded::walk) typed: crate::embedded::receiver_types::Pending,
    pub(in crate::embedded::walk) scope_ids: Vec<u32>,
    pub(in crate::embedded::walk) scope_loop_depths: FxHashMap<u32, usize>,
    pub(in crate::embedded::walk) next_scope_id: u32,
    pub(in crate::embedded::walk) function_ids: Vec<u32>,
    pub(in crate::embedded::walk) next_function_id: u32,
    pub(in crate::embedded::walk) callback_frames: Vec<bool>,
    pub(in crate::embedded::walk) transaction_callbacks:
        crate::embedded::scoped_bindings::TransactionCallbacks,
    pub(super) next_event: u32,
    pub(super) aliases: HashMap<(u32, String), Vec<Origin>>,
    pub(super) escapes: HashMap<Origin, Vec<Escape>>,
    pub(super) exempt_object_spans: crate::fx::FxHashSet<u32>,
    pub(super) call_object_spans: FxHashMap<u32, ((u32, u32), crate::fx::FxHashSet<String>)>,
    pub(in crate::embedded::walk) opened_forwarded:
        FxHashMap<(u32, u32), Vec<crate::embedded::walk::inventory_helpers::ExecutorSlot>>,
    pub(in crate::embedded::walk) fresh_parameters: crate::fx::FxHashSet<u32>,
    pub(in crate::embedded::walk) in_thrown_new: bool,
    pub(in crate::embedded::walk) immediate: Option<u32>,
    pub(in crate::embedded::walk) immediate_owners: FxHashMap<u32, (Option<u32>, Option<u32>)>,
    pub(in crate::embedded::walk) loop_inputs: FxHashMap<u32, oxc_span::Span>,
    parameter_calls: Vec<parameter::ParameterCall>,
    replacements: FxHashMap<u32, Vec<parameter::Replacement>>,
    aggregate_receivers: aggregate::AggregateReceivers,
    reads: parameter::choices::Reads,
    captures: Vec<captures::QueryCapture>,
    capture_indices: FxHashMap<u32, FxHashMap<String, Vec<usize>>>,
    captured_calls: Vec<captures::CapturedCall>,
    pub(in crate::embedded::walk) calls: Vec<MemberCall>,
}

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn push_member_scope(&mut self) {
        self.member_query_proof.next_scope_id += 1;
        let id = self.member_query_proof.next_scope_id;
        self.member_query_proof.scope_ids.push(id);
        self.member_query_proof
            .scope_loop_depths
            .insert(id, self.loop_depth);
    }

    pub(in crate::embedded::walk) fn namespace_expression(
        &self,
        expression: &Expression<'_>,
    ) -> bool {
        match unwrap_ts_wrappers(expression) {
            Expression::Identifier(identifier) => {
                let name = identifier.name.as_str();
                match self
                    .scopes
                    .iter()
                    .enumerate()
                    .rev()
                    .find(|(_, scope)| scope.contains_key(name))
                {
                    Some((index, scope)) => {
                        scope[name].executor_alias == Some(true)
                            && self.namespace_proofs[index].contains(name)
                    }
                    None => self.imported_namespace_names.contains_key(name),
                }
            }
            Expression::CallExpression(call) => self.configured_require(call),
            Expression::ConditionalExpression(value) => {
                self.namespace_expression(&value.consequent)
                    || self.namespace_expression(&value.alternate)
            }
            _ => false,
        }
    }

    pub(in crate::embedded::walk) fn note_member_call(
        &mut self,
        sequence: u32,
        call: &CallExpression<'_>,
        receiver: &Expression<'_>,
    ) {
        let origins = self.member_origins(receiver);
        let retain_literal_on_escape = !self.executor_options.track_transaction_helpers
            && !origins.is_empty()
            && origins
                .iter()
                .all(|origin| matches!(origin, Origin::Binding(_, _)))
            && crate::embedded::first_call_argument(call).is_some_and(|argument| {
                match unwrap_ts_wrappers(argument) {
                    Expression::StringLiteral(_) => true,
                    Expression::TemplateLiteral(template) => template.expressions.is_empty(),
                    _ => false,
                }
            });
        let owner = self
            .member_query_proof
            .function_ids
            .last()
            .copied()
            .unwrap_or(0);
        let event = self.member_query_proof.next_event;
        self.member_query_proof.next_event += 1;
        self.member_query_proof.calls.push(MemberCall {
            sequence,
            span: (call.span.start, call.span.end),
            origins,
            owner,
            event,
            retain_literal_on_escape,
        });
    }

    pub(in crate::embedded::walk) fn revoke_query_receiver(&mut self, receiver: &Expression<'_>) {
        self.revoke_receiver_at(receiver, EscapeKind::Exposed, None);
    }

    pub(in crate::embedded::walk) fn revoke_mutated_query_member(
        &mut self,
        receiver: &Expression<'_>,
    ) {
        if self.executor_options.track_transaction_helpers {
            self.mutate_transaction_receiver(receiver);
        }
        self.revoke_receiver_at(receiver, EscapeKind::MemberWrite, None);
    }

    pub(super) fn is_opened_transaction_origin(&self, origin: &Origin, offset: u32) -> bool {
        let Origin::Binding(scope_id, name) = origin else {
            return false;
        };
        if *scope_id == 0 || self.capture_scope(name.as_str()) != Some(*scope_id) {
            return false;
        }
        self.scoped
            .transactions
            .get(name.as_str())
            .is_some_and(|spans| {
                spans.iter().any(|span| {
                    span.start <= offset
                        && offset < span.end
                        && (self.scoped.transaction_callbacks.contains(&span.start)
                            || !self.scoped.transaction_parameters.contains(&span.start))
                })
            })
    }

    pub(super) fn all_opened_transaction_origins(
        &self,
        expr: &Expression<'_>,
        offset: u32,
    ) -> bool {
        let arg = crate::embedded::walk::inventory_helpers::unwrap_empty_object_fallback(expr);
        let origins = self.aggregate_all_origins(arg);
        !origins.is_empty()
            && origins
                .iter()
                .all(|origin| self.is_opened_transaction_origin(origin, offset))
    }
}
