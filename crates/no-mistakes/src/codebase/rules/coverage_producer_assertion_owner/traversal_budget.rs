use super::*;

pub(in super::super) struct Budget<'a>(Seen<'a>);

impl<'a> Budget<'a> {
    pub(in super::super) fn new(root: &Visit<'a>) -> Self {
        Self([(root.node.clone(), root.entry.key())].into_iter().collect())
    }

    pub(in super::super) fn is_full(&self, max_nodes: usize) -> bool {
        self.0.len() >= max_nodes
    }

    pub(super) fn contains(&self, key: &VisitKey<'a>) -> bool {
        self.0.contains(key)
    }

    pub(super) fn admit(
        &mut self,
        key: &VisitKey<'a>,
        depth: usize,
        limits: (usize, usize),
        parent: &NodeId,
        out: &mut Outcome,
    ) -> bool {
        self.admit_checked(key, depth, limits, parent, out).0
    }

    pub(super) fn admit_checked(
        &mut self,
        key: &VisitKey<'a>,
        depth: usize,
        (max_depth, max_nodes): (usize, usize),
        parent: &NodeId,
        out: &mut Outcome,
    ) -> (bool, bool, bool) {
        let depth_limited = depth > max_depth;
        let exhausted = self.0.len() >= max_nodes && !self.0.contains(key);
        if depth_limited {
            out.limit("maxDepth", max_depth, parent);
        }
        if exhausted {
            out.limit("maxNodes", max_nodes, parent);
        }
        if depth_limited || exhausted {
            return (false, depth_limited, exhausted);
        }
        self.0.insert(key.clone());
        (true, false, false)
    }
}
