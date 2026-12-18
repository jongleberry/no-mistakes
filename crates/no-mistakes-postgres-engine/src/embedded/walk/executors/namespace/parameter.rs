pub(super) mod choices;
use super::{unwrap_ts_wrappers, Expression, Origin, ScopeVisitor};

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn parameter_path(
        &self,
        receiver: &Expression<'_>,
    ) -> Option<(u32, Vec<String>)> {
        let mut path = Vec::new();
        let mut root = unwrap_ts_wrappers(receiver);
        loop {
            root = match root {
                Expression::StaticMemberExpression(member) => {
                    path.push(member.property.name.to_string());
                    unwrap_ts_wrappers(&member.object)
                }
                Expression::ComputedMemberExpression(member) => {
                    let Expression::StringLiteral(key) = unwrap_ts_wrappers(&member.expression)
                    else {
                        return None;
                    };
                    path.push(no_mistakes_ts_facts::ast::js_literal(key).to_string());
                    unwrap_ts_wrappers(&member.object)
                }
                _ => break,
            };
        }
        let Expression::Identifier(id) = root else {
            return None;
        };
        let identity = self
            .binding(id.name.as_str())
            .and_then(|binding| binding.value_identity)?;
        path.reverse();
        Some((identity.get() - 1, path))
    }

    pub(super) fn member_origins(&self, receiver: &Expression<'_>) -> Vec<Origin> {
        let mut origins = self.receiver_origins(receiver);
        if origins.is_empty() && !self.executor_options.executor_type_names.is_empty() {
            if let Some((start, path)) = self.parameter_path(receiver) {
                if self.scoped.parameters.contains(start) {
                    origins.push(Origin::Binding(start, format!("\0{path:?}")));
                }
            }
        }
        origins
    }
}

use crate::embedded::UnprovenMemberQuery;

pub(super) struct Replacement {
    parent: Vec<String>,
    key: Option<String>,
    context: Context,
}

pub(super) struct ParameterCall {
    start: u32,
    path: Vec<String>,
    sequence: u32,
    span: (u32, u32),
    site: Option<UnprovenMemberQuery>,
    context: Context,
}

struct Context {
    function: Option<u32>,
    execution_loop: Option<u32>,
    local_loop: Option<u32>,
    event: u32,
    branches: Vec<(Option<u32>, u32, bool)>,
}

impl Replacement {
    fn reaches(&self, path: &[String], read: &Context, fresh: bool) -> bool {
        let Some(child) = path
            .strip_prefix(self.parent.as_slice())
            .and_then(|rest| rest.first())
        else {
            return false;
        };
        if self.key.as_ref().is_some_and(|key| key != child) {
            return false;
        }
        let write = &self.context;
        // A deferred body or another iteration may observe a later write.
        // Only a shared loop can carry the write back to this particular call.
        // A new argument owns its top-level properties for one invocation.
        // Objects inside it may still be shared across invocations.
        let (left, right) = if fresh && self.parent.is_empty() {
            (write.local_loop, read.local_loop)
        } else {
            (write.execution_loop, read.execution_loop)
        };
        if left.is_some() && left == right {
            return true;
        }
        (write.event <= read.event || write.function != read.function)
            && !write
                .branches
                .iter()
                .any(|&(owner, id, arm)| read.branches.contains(&(owner, id, !arm)))
    }
}

impl ScopeVisitor<'_> {
    fn parameter_context(&self, offset: u32) -> Context {
        let (function, execution_loop) = self.parameter_execution(offset);
        Context {
            function,
            execution_loop,
            local_loop: self.execution_loop.filter(|_| execution_loop.is_some()),
            event: self.member_query_proof.next_event,
            branches: self.call_fragment_state.param_append_branches.clone(),
        }
    }

    pub(in crate::embedded::walk) fn note_parameter_call(
        &mut self,
        start: u32,
        path: Vec<String>,
        sequence: u32,
        span: (u32, u32),
        site: Option<UnprovenMemberQuery>,
    ) {
        let context = self.parameter_context(span.0);
        self.member_query_proof.parameter_calls.push(ParameterCall {
            start,
            path,
            sequence,
            span,
            site,
            context,
        });
    }

    pub(super) fn discard_replaced_parameters(&mut self) {
        let proof = &mut self.member_query_proof;
        let mut spans = crate::fx::FxHashSet::default();
        for call in proof.parameter_calls.drain(..) {
            let Some(writes) = proof.replacements.get(&call.start) else {
                continue;
            };
            let fresh = proof.fresh_parameters.contains(&call.start);
            if !writes
                .iter()
                .any(|write| write.reaches(&call.path, &call.context, fresh))
            {
                continue;
            }
            spans.insert(call.span);
            proof.typed.requests.remove(&call.sequence);
            let pending = self.diagnostic_member_queries.remove(&call.sequence);
            self.unproven_member_queries.extend(call.site.or(pending));
        }
        if !spans.is_empty() {
            self.pending_calls.retain(|call| {
                !self
                    .pending_spans
                    .get(&call.seq)
                    .is_some_and(|span| spans.contains(span))
            });
            self.pending_spans.retain(|_, span| !spans.contains(span));
            self.discard_call_spans_in(&spans);
        }
    }

    pub(in crate::embedded::walk) fn revoke_parameter_property(
        &mut self,
        receiver: &Expression<'_>,
        member: &oxc_ast::ast::MemberExpression<'_>,
    ) {
        if self.executor_options.executor_type_names.is_empty() {
            return;
        }
        let Some((start, parent)) = self.parameter_path(receiver) else {
            return;
        };
        if self.scoped.parameters.contains(start) {
            let key = member
                .static_property_name()
                .and_then(|name| name.as_str())
                .map(str::to_owned);
            let context = self.parameter_context(oxc_span::GetSpan::span(member).start);
            self.member_query_proof
                .replacements
                .entry(start)
                .or_default()
                .push(Replacement {
                    parent,
                    key,
                    context,
                });
        }
    }
}
