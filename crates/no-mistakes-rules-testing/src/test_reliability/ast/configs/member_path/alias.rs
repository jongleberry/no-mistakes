use oxc_semantic::{NodeId, SymbolId};
use rustc_hash::FxHashSet;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(in super::super) enum WriteNode {
    Symbol(SymbolId),
    Decl(NodeId),
}

#[derive(Default)]
pub(in super::super) struct AliasTargets {
    out: Vec<WriteNode>,
    seen: FxHashSet<WriteNode>,
}

impl AliasTargets {
    pub(in super::super) fn push(&mut self, node: WriteNode) {
        if self.seen.insert(node) {
            self.out.push(node);
        }
    }

    pub(in super::super) fn into_vec(self) -> Vec<WriteNode> {
        self.out
    }
}
