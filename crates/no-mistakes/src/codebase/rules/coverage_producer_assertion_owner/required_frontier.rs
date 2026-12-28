use super::{NodeId, Outcome, FxHashMap, VisitKey, VecDeque, Visit, Budget, Options};
use std::collections::BTreeMap;
use no_mistakes_testing_engine::coverage_producer_assertion_owner as proofs;
pub(super) use proofs::ObligationKind;
use proofs::MemberProofs;

#[derive(Default)]
pub(in super::super) struct RequiredFrontier<'a> {
    scheduled: FxHashMap<VisitKey<'a>, (usize, Option<usize>)>,
    pending: BTreeMap<usize, VecDeque<(Visit<'a>, NodeId)>>,
    proofs: MemberProofs<NodeId>,
}

impl<'a> RequiredFrontier<'a> {
    pub(super) fn enqueue(
        &mut self,
        visit: Visit<'a>,
        parent: &NodeId,
        limits: (usize, usize),
        budget: &mut Budget<'a>,
        out: &mut Outcome,
    ) {
        let proof = self.schedule(visit, parent, limits, budget, out);
        self.proofs.require(proof);
    }

    pub(super) fn require_group(&mut self, kind: ObligationKind, proofs: Vec<usize>) {
        self.proofs.require_group(kind, proofs);
    }

    pub(super) fn schedule(
        &mut self,
        visit: Visit<'a>,
        parent: &NodeId,
        limits: (usize, usize),
        budget: &mut Budget<'a>,
        out: &mut Outcome,
    ) -> usize {
        let key = (visit.node.clone(), visit.entry.key());
        let (proof, shallowest) = self
            .scheduled
            .entry(key.clone())
            .or_insert_with(|| (self.proofs.add(visit.node.clone()), None));
        let proof = *proof;
        if shallowest.is_some_and(|depth| depth <= visit.depth) {
            return proof;
        }
        let (max_depth, _) = limits;
        if visit.depth <= max_depth && !budget.admit(&key, visit.depth, limits, parent, out) {
            return proof;
        }
        *shallowest = Some(visit.depth);
        self.pending
            .entry(visit.depth)
            .or_default()
            .push_back((visit, parent.clone()));
        proof
    }

    pub(in super::super) fn pop(
        &mut self,
        options: &Options,
        budget: &mut Budget<'a>,
        out: &mut Outcome,
    ) -> Option<Visit<'a>> {
        while let Some(mut batch) = self.pending.first_entry() {
            let (visit, parent) = batch.get_mut().pop_front().expect("nonempty depth");
            if batch.get().is_empty() {
                batch.remove();
            }
            let key = (visit.node.clone(), visit.entry.key());
            let (proof, shallowest) = self.scheduled[&key];
            if shallowest != Some(visit.depth) {
                continue;
            }
            // Delay depth cutoffs until all shallower proofs can replace them.
            let max_depth = options.max_depth.unwrap_or(64);
            if visit.depth > max_depth {
                let max_nodes = options.max_nodes.unwrap_or(10000);
                budget.admit(
                    &key,
                    visit.depth,
                    (max_depth, max_nodes),
                    &parent,
                    out,
                );
                continue;
            }
            self.proofs.current = proof;
            return Some(visit);
        }
        None
    }

    pub(in super::super) fn has_pending(&self) -> bool {
        !self.pending.is_empty()
    }

    pub(in super::super) fn record(&mut self, outcome: &Outcome) {
        self.proofs.record(&proofs::Observation {
            assertion: outcome.assertion,
            unresolved_members: outcome.unresolved_members,
            uncertain: outcome.uncertain_from_memo
                || !outcome.causes.is_empty()
                || !outcome.source_failures.is_empty(),
        });
    }

    pub(in super::super) fn finish(self, outcome: &mut Outcome) {
        self.proofs.finish(
            &mut outcome.assertion,
            &mut outcome.unresolved_members,
            &mut outcome.missing_members,
        );
    }
}
