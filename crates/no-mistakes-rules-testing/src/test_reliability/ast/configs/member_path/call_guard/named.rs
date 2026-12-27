use super::super::super::super::Collector;
use super::super::super::constants::NamedFnBoundary;
use super::super::is_transparent_wrapper;
use super::FnBoundary;
use oxc_ast::ast::BindingPattern;
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::GetSpan;
use rustc_hash::FxHashSet;

impl Collector<'_, '_> {
    fn local_fn_symbol(&self, fn_id: NodeId) -> Option<SymbolId> {
        let nodes = self.bindings.semantic.nodes();
        if let AstKind::Function(func) = nodes.kind(fn_id) {
            return func.id.as_ref().and_then(|id| id.symbol_id.get());
        }
        let mut span = nodes.kind(fn_id).span();
        for parent_id in nodes.ancestor_ids(fn_id) {
            let parent = nodes.kind(parent_id);
            if is_transparent_wrapper(parent) {
                span = parent.span();
                continue;
            }
            if let AstKind::VariableDeclarator(decl) = parent {
                if decl.init.as_ref().is_some_and(|i| i.span() == span) {
                    if let BindingPattern::BindingIdentifier(id) = &decl.id {
                        return id.symbol_id.get();
                    }
                }
            }
            return None;
        }
        None
    }

    fn is_directly_exported_fn(&self, fn_id: NodeId) -> bool {
        let nodes = self.bindings.semantic.nodes();
        let mut span = nodes.kind(fn_id).span();
        for parent_id in nodes.ancestor_ids(fn_id) {
            let parent = nodes.kind(parent_id);
            if is_transparent_wrapper(parent) {
                span = parent.span();
                continue;
            }
            return match parent {
                AstKind::ExportNamedDeclaration(_)
                | AstKind::ExportDefaultDeclaration(_)
                | AstKind::TSExportAssignment(_) => true,
                AstKind::VariableDeclarator(decl)
                    if decl.init.as_ref().is_some_and(|i| i.span() == span) =>
                {
                    matches!(
                        nodes.parent_kind(nodes.parent_id(parent_id)),
                        AstKind::ExportNamedDeclaration(_)
                    )
                }
                _ => false,
            };
        }
        false
    }

    fn classify_fn_ref(&self, node_id: NodeId) -> Option<Option<NodeId>> {
        let nodes = self.bindings.semantic.nodes();
        let mut span = nodes.kind(node_id).span();
        for parent_id in nodes.ancestor_ids(node_id) {
            let parent = nodes.kind(parent_id);
            if is_transparent_wrapper(parent) {
                span = parent.span();
                continue;
            }
            return match parent {
                AstKind::ExportSpecifier(_)
                | AstKind::ExportDefaultDeclaration(_)
                | AstKind::TSExportAssignment(_) => None,
                AstKind::CallExpression(call)
                    if (!call.optional && call.callee.span() == span)
                        || self.bindings.call(&call.callee).is_some()
                        || self.is_test_call(call) =>
                {
                    Some(Some(parent_id))
                }
                _ => Some(None),
            };
        }
        Some(None)
    }

    pub(super) fn named_fn_boundary(
        &self,
        fn_id: NodeId,
        visited: &mut FxHashSet<SymbolId>,
    ) -> FnBoundary {
        if self.is_directly_exported_fn(fn_id) {
            return FnBoundary::Stop;
        }
        let Some(sym) = self.local_fn_symbol(fn_id) else {
            return FnBoundary::Uncertain;
        };
        let scope = self.bindings.semantic.scoping();
        let immutable = self.read_constants.cached_immutable(sym, || {
            !scope.get_resolved_references(sym).any(|r| r.is_write())
        });
        if !immutable {
            return FnBoundary::Uncertain;
        }
        if visited.contains(&sym) {
            return FnBoundary::Uncertain;
        }
        if let Some(cached) = self.read_constants.fn_cache.get_named_fn_boundary(sym) {
            return map_named_boundary(cached);
        }
        visited.insert(sym);
        let boundary = self.compute_named_fn_boundary(sym, visited);
        visited.remove(&sym);
        if visited.is_empty() {
            self.read_constants
                .fn_cache
                .insert_named_fn_boundary(sym, boundary);
        }
        map_named_boundary(boundary)
    }

    fn compute_named_fn_boundary(
        &self,
        sym: SymbolId,
        visited: &mut FxHashSet<SymbolId>,
    ) -> NamedFnBoundary {
        let scope = self.bindings.semantic.scoping();
        let mut refs = Vec::new();
        for r in scope.get_resolved_references(sym).filter(|r| !r.is_write()) {
            match self.classify_fn_ref(r.node_id()) {
                None => return NamedFnBoundary::Stop,
                Some(call_id) => refs.push(call_id),
            }
        }
        match refs.as_slice() {
            [] => NamedFnBoundary::Uncertain,
            [Some(call_id)] => NamedFnBoundary::SingleCall(*call_id),
            _ if refs.iter().flatten().any(|&call_id| {
                let c = self.call_enclosing_choices_inner(call_id, visited);
                c.is_empty() && !c.is_uncertain()
            }) =>
            {
                NamedFnBoundary::Stop
            }
            _ => NamedFnBoundary::Uncertain,
        }
    }
}

fn map_named_boundary(boundary: NamedFnBoundary) -> FnBoundary {
    match boundary {
        NamedFnBoundary::SingleCall(id) => FnBoundary::Jump(id),
        NamedFnBoundary::Stop => FnBoundary::Stop,
        NamedFnBoundary::Uncertain => FnBoundary::Uncertain,
    }
}
