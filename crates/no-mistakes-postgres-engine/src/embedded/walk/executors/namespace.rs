use super::ScopeVisitor;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression};
use std::collections::HashMap;

mod aggregate;
mod arguments;
mod captures;
mod identity;
mod parameter;
mod proof;
pub(super) use identity::Origin;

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
    kind: EscapeKind,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EscapeKind {
    Passed,
    Exposed,
    MemberWrite,
}

#[derive(Default)]
pub(crate) struct MemberQueryProof {
    pub(in crate::embedded::walk) immutable_choice: bool,
    pub(in crate::embedded::walk) choices: crate::fx::FxHashMap<
        u32,
        crate::fx::FxHashMap<String, crate::embedded::receiver_types::Choice>,
    >,
    pub(in crate::embedded::walk) typed: crate::embedded::receiver_types::Pending,
    pub(in crate::embedded::walk) scope_ids: Vec<u32>,
    pub(in crate::embedded::walk) next_scope_id: u32,
    pub(in crate::embedded::walk) function_ids: Vec<u32>,
    pub(in crate::embedded::walk) next_function_id: u32,
    pub(in crate::embedded::walk) callback_frames: Vec<bool>,
    pub(in crate::embedded::walk) transaction_callbacks:
        crate::embedded::scoped_bindings::TransactionCallbacks,
    pub(super) next_event: u32,
    pub(super) aliases: HashMap<(u32, String), Vec<Origin>>,
    pub(super) escapes: HashMap<Origin, Vec<Escape>>,
    pub(in crate::embedded::walk) fresh_parameters: crate::fx::FxHashSet<u32>,
    pub(in crate::embedded::walk) immediate: Option<u32>,
    pub(in crate::embedded::walk) immediate_owners:
        crate::fx::FxHashMap<u32, (Option<u32>, Option<u32>)>,
    pub(in crate::embedded::walk) loop_inputs: crate::fx::FxHashMap<u32, oxc_span::Span>,
    parameter_calls: Vec<parameter::ParameterCall>,
    replacements: crate::fx::FxHashMap<u32, Vec<parameter::Replacement>>,
    aggregate_receivers: aggregate::AggregateReceivers,
    captures: Vec<captures::QueryCapture>,
    capture_indices: crate::fx::FxHashMap<u32, crate::fx::FxHashMap<String, Vec<usize>>>,
    captured_calls: Vec<captures::CapturedCall>,
    pub(in crate::embedded::walk) calls: Vec<MemberCall>,
}

impl ScopeVisitor<'_> {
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
        // Holders, returns, and aliases can replace `.query` after the copy.
        self.revoke_receiver(receiver, EscapeKind::Exposed);
    }

    pub(in crate::embedded::walk) fn revoke_mutated_query_member(
        &mut self,
        receiver: &Expression<'_>,
    ) {
        if self.executor_options.track_transaction_helpers {
            self.mutate_transaction_receiver(receiver);
        }
        self.revoke_receiver(receiver, EscapeKind::MemberWrite);
    }

    fn revoke_receiver(&mut self, receiver: &Expression<'_>, kind: EscapeKind) {
        if let Expression::Identifier(name) = unwrap_ts_wrappers(receiver) {
            self.escape_query_capture(name.name.as_str());
        }
        match unwrap_ts_wrappers(receiver) {
            Expression::ConditionalExpression(value) => {
                self.revoke_receiver(&value.consequent, kind);
                self.revoke_receiver(&value.alternate, kind);
                return;
            }
            Expression::LogicalExpression(value) => {
                self.revoke_receiver(&value.left, kind);
                self.revoke_receiver(&value.right, kind);
                return;
            }
            Expression::SequenceExpression(value) => {
                if let Some(last) = value.expressions.last() {
                    self.revoke_receiver(last, kind);
                }
                return;
            }
            _ => {}
        }
        let mut origins = self.member_origins(receiver);
        if kind == EscapeKind::MemberWrite && origins.is_empty() {
            origins = self.aggregate_member_origins(receiver).to_vec();
        }
        let owner = self
            .member_query_proof
            .function_ids
            .last()
            .copied()
            .unwrap_or(0);
        let event = self.member_query_proof.next_event;
        self.member_query_proof.next_event += 1;
        for origin in origins {
            self.member_query_proof
                .escapes
                .entry(origin)
                .or_default()
                .push(Escape {
                    owner,
                    event,
                    in_loop: self.loop_depth > 0,
                    kind,
                });
        }
    }
}
