use super::{plan::path_confidence, Confidence};
use no_mistakes::codebase::dependencies::graph::{EdgeKind, NodeId};
use std::collections::{HashMap, HashSet, VecDeque};

/// Order for one search with several starts. The nearest start must not lower
/// the confidence that a farther one gives, so a weaker edge waits until the
/// stronger ones lead nowhere new. A search with one start takes every edge at
/// once.
pub(in crate::tests) struct StrongestFirst {
    weakest_taken: Confidence,
    waiting: Vec<(NodeId, NodeId, EdgeKind)>,
}

impl StrongestFirst {
    pub(in crate::tests) fn new(starts: &[NodeId]) -> Self {
        Self {
            weakest_taken: if starts.len() > 1 {
                Confidence::High
            } else {
                Confidence::Low
            },
            waiting: Vec::new(),
        }
    }

    /// Seeds a search whose starts arrive through initial edges
    /// `(parent, start, kind)`. Strong edges enter the queue right away;
    /// weaker edges wait until stronger paths are exhausted.
    pub(in crate::tests) fn seed_prefixed(
        prefixed: &[(NodeId, NodeId, EdgeKind)],
        visited: &mut HashSet<NodeId>,
        parents: &mut HashMap<NodeId, (NodeId, EdgeKind)>,
        queue: &mut VecDeque<NodeId>,
    ) -> Self {
        let mut later = Self {
            weakest_taken: if prefixed.len() > 1 {
                Confidence::High
            } else {
                Confidence::Low
            },
            waiting: Vec::new(),
        };
        for (parent, child, kind) in prefixed {
            if !visited.contains(child) && !later.defers(parent, child, *kind) {
                visited.insert(child.clone());
                parents.insert(child.clone(), (parent.clone(), *kind));
                queue.push_back(child.clone());
            }
        }
        later
    }

    /// Keeps an edge for later when it is too weak for now.
    pub(in crate::tests) fn defers(
        &mut self,
        parent: &NodeId,
        child: &NodeId,
        kind: EdgeKind,
    ) -> bool {
        let defers = path_confidence(&[kind]) < self.weakest_taken;
        if defers {
            self.waiting.push((parent.clone(), child.clone(), kind));
        }
        defers
    }

    /// The next node once the queue is empty, reached through a weaker edge.
    pub(in crate::tests) fn resume(
        &mut self,
        visited: &mut HashSet<NodeId>,
        parents: &mut HashMap<NodeId, (NodeId, EdgeKind)>,
        queue: &mut VecDeque<NodeId>,
    ) -> Option<NodeId> {
        while queue.is_empty() && !self.waiting.is_empty() {
            // Take the strongest edges that wait, and keep the others waiting.
            self.weakest_taken = self
                .waiting
                .iter()
                .fold(Confidence::Low, |strongest, (_, _, kind)| {
                    strongest.max(path_confidence(&[*kind]))
                });
            for (parent, child, kind) in std::mem::take(&mut self.waiting) {
                if !visited.contains(&child) && !self.defers(&parent, &child, kind) {
                    visited.insert(child.clone());
                    parents.insert(child.clone(), (parent, kind));
                    queue.push_back(child);
                }
            }
        }
        queue.pop_front()
    }
}
