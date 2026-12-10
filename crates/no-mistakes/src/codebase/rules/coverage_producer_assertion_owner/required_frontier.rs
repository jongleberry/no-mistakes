use super::*;
use std::collections::BTreeMap;

type VisitKey<'a> = (NodeId, entries::EntryKey<'a>);

#[derive(Default)]
pub(in super::super) struct RequiredFrontier<'a> {
    shallowest: FxHashMap<VisitKey<'a>, usize>,
    pending: BTreeMap<usize, VecDeque<(Visit<'a>, NodeId)>>,
}

impl<'a> RequiredFrontier<'a> {
    pub(super) fn enqueue(
        &mut self,
        visit: Visit<'a>,
        parent: &NodeId,
        limits: (usize, usize),
        remaining: &mut usize,
        out: &mut Outcome,
    ) {
        let key = (visit.node.clone(), visit.entry.key());
        let previous = self.shallowest.get(&key).copied();
        if previous.is_some_and(|depth| depth <= visit.depth) {
            return;
        }
        let (max_depth, _) = limits;
        // A shallower route reuses the slot already reserved for this proof.
        if visit.depth <= max_depth
            && previous.is_none_or(|depth| depth > max_depth)
            && !admit(parent, visit.depth - 1, limits, remaining, out)
        {
            out.unresolved_members = true;
            return;
        }
        self.shallowest.insert(key, visit.depth);
        self.pending
            .entry(visit.depth)
            .or_default()
            .push_back((visit, parent.clone()));
    }

    pub(in super::super) fn pop(
        &mut self,
        options: &Options,
        remaining: &mut usize,
        out: &mut Outcome,
    ) -> Option<Visit<'a>> {
        while let Some(mut batch) = self.pending.first_entry() {
            let (visit, parent) = batch.get_mut().pop_front().expect("nonempty depth");
            if batch.get().is_empty() {
                batch.remove();
            }
            let key = (visit.node.clone(), visit.entry.key());
            if self.shallowest[&key] != visit.depth {
                continue;
            }
            // Delay depth cutoffs until all shallower proofs can replace them.
            let max_depth = options.max_depth.unwrap_or(64);
            if visit.depth > max_depth {
                let max_nodes = options.max_nodes.unwrap_or(10000);
                admit(
                    &parent,
                    visit.depth - 1,
                    (max_depth, max_nodes),
                    remaining,
                    out,
                );
                out.unresolved_members = true;
                continue;
            }
            return Some(visit);
        }
        None
    }
}
