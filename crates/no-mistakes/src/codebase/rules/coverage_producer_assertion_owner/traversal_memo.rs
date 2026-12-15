use super::{FxHashMap, VisitKey, Outcome, Visit, Options, Budget, VecDeque};

#[path = "traversal_memo/scc.rs"]
mod scc;
#[path = "traversal_memo/trace.rs"]
mod trace;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "traversal_memo/tests.rs"]
mod tests;
pub(in super::super) use trace::WalkTrace;

#[derive(Clone, Copy)]
pub(super) struct SubtreeSummary {
    pub(super) assertion: bool,
    pub(super) unresolved_members: bool,
    pub(super) has_uncertainty: bool,
    pub(super) max_hops: usize,
}

#[derive(Default)]
pub(in super::super) struct WalkMemo<'a> {
    entries: FxHashMap<VisitKey<'a>, SubtreeSummary>,
    edges: FxHashMap<VisitKey<'a>, Vec<VisitKey<'a>>>,
}

impl<'a> WalkMemo<'a> {
    pub(super) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub(super) fn get(
        &self,
        key: &VisitKey<'a>,
        depth: usize,
        max_depth: usize,
    ) -> Option<SubtreeSummary> {
        let summary = *self.entries.get(key)?;
        (depth.saturating_add(summary.max_hops) <= max_depth).then_some(summary)
    }

    pub(in super::super) fn commit(&mut self, trace: WalkTrace<'a>) {
        scc::condense(&mut self.entries, &mut self.edges, trace);
    }

    pub(in super::super) fn reuse_member(
        &self,
        visit: &Visit<'a>,
        options: &Options,
    ) -> Option<Outcome> {
        if self.entries.is_empty() {
            return None;
        }
        let max_depth = options.max_depth.unwrap_or(64);
        let key = (visit.node.clone(), visit.entry.key());
        let summary = self.get(&key, visit.depth, max_depth)?;
        let mut proof = Outcome::default();
        apply_summary(summary, &mut proof);
        Some(proof)
    }

    pub(super) fn collect_covered(
        &self,
        roots: Vec<(VisitKey<'a>, usize)>,
        max_depth: usize,
        budget: &Budget<'a>,
        covered: &mut FxHashMap<VisitKey<'a>, usize>,
    ) {
        let mut queue = VecDeque::new();
        for (key, depth) in roots {
            if covered.get(&key).is_none_or(|&prev| depth < prev) {
                covered.insert(key.clone(), depth);
                queue.push_back((key, depth));
            }
        }
        while let Some((key, depth)) = queue.pop_front() {
            if depth >= max_depth || covered.get(&key).copied() != Some(depth) {
                continue;
            }
            for next in self.edges.get(&key).into_iter().flatten() {
                let next_depth = depth + 1;
                if budget.contains(next) && covered.get(next).is_none_or(|&prev| next_depth < prev)
                {
                    covered.insert(next.clone(), next_depth);
                    queue.push_back((next.clone(), next_depth));
                }
            }
        }
    }
}

pub(super) fn apply_summary(summary: SubtreeSummary, out: &mut Outcome) {
    out.assertion |= summary.assertion;
    out.unresolved_members |= summary.unresolved_members;
    out.uncertain_from_memo |= summary.has_uncertainty;
}
