use super::vite::DefaultExport;
use super::vite_bindings::{resolve_ref, RemixBindings};
use super::vite_require::{is_unshadowed_remix_require, is_unshadowed_remix_require_call};
use super::vite_walk::EdgeCollector;
use crate::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::{
    CallExpression, Expression, IdentifierReference, Program, StaticMemberExpression,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::{ScopeFlags, Scoping, SymbolId};

pub(super) struct RefCollector<'a> {
    scoping: &'a Scoping,
    namespaces: &'a FxHashSet<SymbolId>,
    pub(super) refs: FxHashSet<SymbolId>,
    pub(super) hit_ns: bool,
}

impl<'a> RefCollector<'a> {
    pub(super) fn new(scoping: &'a Scoping, namespaces: &'a FxHashSet<SymbolId>) -> Self {
        Self {
            scoping,
            namespaces,
            refs: FxHashSet::default(),
            hit_ns: false,
        }
    }
}

impl<'a> Visit<'a> for RefCollector<'a> {
    fn visit_static_member_expression(&mut self, expr: &StaticMemberExpression<'a>) {
        if let Expression::Identifier(id) = expr.object.get_inner_expression() {
            if let Some(sym) = resolve_ref(self.scoping, id) {
                if self.namespaces.contains(&sym) {
                    if expr.property.name == "vitePlugin" {
                        self.hit_ns = true;
                    }
                    return;
                }
            }
        }
        if is_unshadowed_remix_require(&expr.object, self.scoping) {
            if expr.property.name == "vitePlugin" {
                self.hit_ns = true;
            }
            return;
        }
        walk::walk_static_member_expression(self, expr);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if is_unshadowed_remix_require_call(call, self.scoping) {
            self.hit_ns = true;
            return;
        }
        walk::walk_call_expression(self, call);
    }

    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        if let Some(sym) = resolve_ref(self.scoping, id) {
            if self.namespaces.contains(&sym) {
                self.hit_ns = true;
            } else {
                self.refs.insert(sym);
            }
        }
        walk::walk_identifier_reference(self, id);
    }
}

pub(super) struct ReachGraph<'a> {
    pub(super) scoping: &'a Scoping,
    pub(super) bindings: &'a RemixBindings,
    edges: FxHashMap<SymbolId, (FxHashSet<SymbolId>, bool)>,
}

impl<'a> ReachGraph<'a> {
    pub(super) fn build(
        program: &'a Program<'a>,
        scoping: &'a Scoping,
        bindings: &'a RemixBindings,
    ) -> Self {
        let mut graph = Self {
            scoping,
            bindings,
            edges: FxHashMap::default(),
        };
        let mut collector = EdgeCollector { graph: &mut graph };
        collector.visit_program(program);
        graph
    }

    pub(super) fn expr_reaches_remix(&self, expr: &Expression<'_>) -> bool {
        let (refs, hit) = self.collect_expr(expr);
        self.reaches(refs, hit)
    }

    pub(super) fn default_reaches_remix(&self, default: &DefaultExport<'_>) -> bool {
        let mut c = RefCollector::new(self.scoping, &self.bindings.namespaces);
        match default {
            DefaultExport::Expr(e) => c.visit_expression(e),
            DefaultExport::Func(f) => c.visit_function(f, ScopeFlags::empty()),
            DefaultExport::Named(id) => c.visit_identifier_reference(id),
        }
        self.reaches(c.refs, c.hit_ns)
    }

    pub(super) fn collect_expr(&self, expr: &Expression<'_>) -> (FxHashSet<SymbolId>, bool) {
        let mut c = RefCollector::new(self.scoping, &self.bindings.namespaces);
        c.visit_expression(expr);
        (c.refs, c.hit_ns)
    }

    pub(super) fn add_edges(&mut self, from: SymbolId, refs: &FxHashSet<SymbolId>, hit: bool) {
        let entry = self.edges.entry(from).or_default();
        entry.0.extend(refs.iter().copied());
        entry.1 |= hit;
    }

    fn reaches(&self, seeds: FxHashSet<SymbolId>, hit: bool) -> bool {
        if hit {
            return true;
        }
        let mut seen = FxHashSet::default();
        let mut stack: Vec<SymbolId> = seeds.into_iter().collect();
        while let Some(sym) = stack.pop() {
            if self.bindings.named.contains(&sym) {
                return true;
            }
            if !seen.insert(sym) {
                continue;
            }
            if let Some((next, next_hit)) = self.edges.get(&sym) {
                if *next_hit {
                    return true;
                }
                stack.extend(next.iter().copied());
            }
        }
        false
    }
}
