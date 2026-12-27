use super::super::super::super::Collector;
use super::super::super::choices::Choices;
use super::super::is_transparent_wrapper;
use super::FnBoundary;
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::GetSpan;
use rustc_hash::FxHashMap;

pub(super) struct BoundarySearch<'ast> {
    pub(super) depth: usize,
    pub(super) visited: FxHashMap<SymbolId, usize>,
    pub(super) active_calls: FxHashMap<NodeId, usize>,
    pub(super) local_uncertain: FxHashMap<SymbolId, usize>,
    pub(super) local_uncertain_calls: FxHashMap<NodeId, (usize, Choices<'ast>)>,
    pub(super) min_back: usize,
}

impl BoundarySearch<'_> {
    pub(super) fn new() -> Self {
        Self {
            depth: 0,
            visited: FxHashMap::default(),
            active_calls: FxHashMap::default(),
            local_uncertain: FxHashMap::default(),
            local_uncertain_calls: FxHashMap::default(),
            min_back: usize::MAX,
        }
    }

    pub(super) fn clear_local(&mut self) {
        self.local_uncertain.clear();
        self.local_uncertain_calls.clear();
    }

    pub(super) fn prune_popped(&mut self, depth: usize) {
        if !self.local_uncertain.is_empty() {
            self.local_uncertain.retain(|_, dep| *dep < depth);
        }
        if !self.local_uncertain_calls.is_empty() {
            self.local_uncertain_calls
                .retain(|_, (dep, _)| *dep < depth);
        }
    }
}

pub(super) fn uncertain_choices<'ast>() -> Choices<'ast> {
    let mut c = Choices::default();
    c.mark_uncertain();
    c
}

impl<'ast> Collector<'_, 'ast> {
    pub(super) fn enclosing_describe_after_fn(
        &self,
        fn_id: NodeId,
        parents: &mut impl Iterator<Item = NodeId>,
        search: &mut BoundarySearch<'ast>,
    ) -> FnBoundary {
        let nodes = self.bindings.semantic.nodes();
        let mut span = nodes.kind(fn_id).span();
        for parent_id in parents {
            let parent = nodes.kind(parent_id);
            if is_transparent_wrapper(parent) {
                span = parent.span();
                continue;
            }
            return match parent {
                AstKind::CallExpression(call) => {
                    if (!call.optional && call.callee.span() == span)
                        || self.bindings.call(&call.callee).is_some()
                        || self.is_test_call(call)
                    {
                        FnBoundary::Continue(call.span)
                    } else {
                        FnBoundary::Uncertain
                    }
                }
                _ => self.named_fn_boundary(fn_id, search),
            };
        }
        self.named_fn_boundary(fn_id, search)
    }

    pub(super) fn enclosing_describe_call(
        &self,
        parents: &mut impl Iterator<Item = NodeId>,
        search: &mut BoundarySearch<'ast>,
    ) -> FnBoundary {
        let nodes = self.bindings.semantic.nodes();
        match parents.next() {
            Some(fn_id)
                if matches!(
                    nodes.kind(fn_id),
                    AstKind::ArrowFunctionExpression(_) | AstKind::Function(_)
                ) =>
            {
                self.enclosing_describe_after_fn(fn_id, parents, search)
            }
            _ => FnBoundary::Stop,
        }
    }
}
