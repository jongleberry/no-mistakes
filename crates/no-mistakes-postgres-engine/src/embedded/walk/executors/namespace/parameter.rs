mod choice_finish;
pub(super) mod choices;
mod path;
mod replacement;

use super::ScopeVisitor;
use crate::embedded::UnprovenMemberQuery;

pub(super) use replacement::Replacement;

pub(super) struct ParameterCall {
    start: u32,
    path: Vec<String>,
    sequence: u32,
    span: (u32, u32),
    site: Option<UnprovenMemberQuery>,
    context: Context,
}

#[derive(Clone)]
pub(super) struct Context {
    pub(super) function: Option<u32>,
    pub(super) execution_loop: Option<u32>,
    pub(super) local_loop: Option<u32>,
    pub(super) event: u32,
    pub(super) branches: Vec<(Option<u32>, u32, bool)>,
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
        if self.member_query_proof.replacements.is_empty() {
            return;
        }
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
        (start, parent): (u32, Vec<String>),
        member: &oxc_ast::ast::MemberExpression<'_>,
        value: Option<&oxc_ast::ast::Expression<'_>>,
    ) {
        if self.scoped.parameters.contains(start) {
            let key = member
                .static_property_name()
                .and_then(|name| name.as_str())
                .map(str::to_owned);
            let offset = oxc_span::GetSpan::span(member).start;
            let context = self.parameter_context(offset);
            let proof = value.and_then(|value| self.replacement_proof(value));
            self.member_query_proof
                .replacements
                .entry(start)
                .or_default()
                .push(Replacement::new(parent, key, context, proof, offset));
        }
    }
}
