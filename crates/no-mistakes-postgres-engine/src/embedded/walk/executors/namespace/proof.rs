use super::super::ScopeVisitor;
use super::identity::Origin;
use super::{captures::QueryCapture, MemberCall};
use crate::embedded::walk::inventory_helpers::{
    downgrade_call_to_dynamic, DeferredMemberDowngrade,
};
use std::collections::HashSet;

mod outcome;
use outcome::{classify, classify_capture, EscapeOutcome};

impl super::Escape {
    pub(super) fn in_execution_context(mut self, proof: &super::MemberQueryProof) -> Self {
        if let Some((owner, outer)) = proof.immediate_owners.get(&self.owner) {
            self.owner = owner.unwrap_or_default();
            self.in_loop |= outer.is_some();
        }
        self
    }
}

pub(super) fn capture_blocks(escape: &super::Escape, call: &MemberCall, _origin: &Origin) -> bool {
    // A top-level `const { query } = ns` copies the function during module
    // evaluation, before any function body runs. A later function does not
    // reach that copy. A copy inside a function is unordered with other
    // functions, and a loop still reaches backward. Function ids start at 1.
    let inside_function = call.owner != 0;
    let reaches = inside_function && (escape.owner != call.owner || escape.in_loop);
    escape.event < call.event || reaches
}

fn captured_call(capture: &QueryCapture) -> MemberCall {
    MemberCall {
        sequence: 0,
        span: (0, 0),
        origins: capture.origins.clone(),
        owner: capture.owner,
        event: capture.event,
        retain_literal_on_escape: false,
    }
}

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn downgrade_escaped_member_calls(&mut self) {
        self.discard_replaced_parameters();
        self.check_choice_reads();
        let defer = self.executor_options.preserve_sql_receiver_identity;
        let mut spans = HashSet::new();
        let mut sequences = HashSet::new();
        let mut deferred = Vec::new();
        for call in &self.member_query_proof.calls {
            match classify(call, &self.member_query_proof, defer) {
                EscapeOutcome::Clean => {}
                EscapeOutcome::Immediate => {
                    spans.insert(call.span);
                    sequences.insert(call.sequence);
                }
                EscapeOutcome::Deferred(escape_calls) => {
                    deferred.push((call.span, escape_calls));
                }
            }
        }
        let mut capture_outcomes = std::collections::HashMap::new();
        for capture in &self.member_query_proof.captures {
            let outcome = if !capture.trusted {
                EscapeOutcome::Immediate
            } else {
                classify_capture(&captured_call(capture), &self.member_query_proof, defer)
            };
            capture_outcomes
                .entry(capture.key.clone())
                .or_insert(EscapeOutcome::Clean)
                .merge(outcome);
        }
        for captured in &self.member_query_proof.captured_calls {
            if let Some(outcome) = capture_outcomes.get(&captured.key) {
                match outcome {
                    EscapeOutcome::Clean => {}
                    EscapeOutcome::Immediate => {
                        spans.insert(captured.span);
                    }
                    EscapeOutcome::Deferred(escape_calls) => {
                        deferred.push((captured.span, escape_calls.clone()));
                    }
                }
            }
        }
        for (call_span, escape_calls) in deferred {
            if !spans.contains(&call_span) {
                self.inventory_helpers
                    .deferred_member_calls
                    .push(DeferredMemberDowngrade {
                        call_span,
                        escape_calls,
                    });
            }
        }
        if spans.is_empty() && sequences.is_empty() {
            return;
        }
        for (call, span) in self.calls.iter_mut().zip(&self.call_spans) {
            if spans.contains(span) {
                downgrade_call_to_dynamic(call);
                call.unproven_receiver_evidence
                    .get_or_insert_default()
                    .mark_opaque();
            }
        }
        for pending in &mut self.pending_calls {
            if sequences.contains(&pending.seq) {
                downgrade_call_to_dynamic(&mut pending.call);
            }
        }
    }
}
