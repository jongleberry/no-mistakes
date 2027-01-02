use super::vite_bindings::resolve_ref;
use super::vite_reach::ReachGraph;
use crate::fx::FxHashSet;
use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, BindingIdentifier, BindingPattern, CallExpression,
    Expression, IdentifierReference, StaticMemberExpression,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::{Scoping, SymbolId};

struct BindingIds(Vec<SymbolId>);

impl<'a> Visit<'a> for BindingIds {
    fn visit_binding_identifier(&mut self, id: &BindingIdentifier<'a>) {
        if let Some(sym) = id.symbol_id.get() {
            self.0.push(sym);
        }
    }
}

pub(super) fn collect_binding_ids(pat: &BindingPattern<'_>) -> Vec<SymbolId> {
    let mut ids = BindingIds(Vec::new());
    ids.visit_binding_pattern(pat);
    ids.0
}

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
        walk::walk_static_member_expression(self, expr);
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

fn root_expr_symbol(expr: &Expression<'_>, scoping: &Scoping) -> Option<SymbolId> {
    match expr.get_inner_expression() {
        Expression::Identifier(id) => resolve_ref(scoping, id),
        Expression::StaticMemberExpression(m) => root_expr_symbol(&m.object, scoping),
        Expression::ComputedMemberExpression(m) => root_expr_symbol(&m.object, scoping),
        _ => None,
    }
}

fn root_target_symbol(target: &AssignmentTarget<'_>, scoping: &Scoping) -> Option<SymbolId> {
    match target {
        AssignmentTarget::AssignmentTargetIdentifier(id) => resolve_ref(scoping, id),
        AssignmentTarget::StaticMemberExpression(m) => root_expr_symbol(&m.object, scoping),
        AssignmentTarget::ComputedMemberExpression(m) => root_expr_symbol(&m.object, scoping),
        _ => None,
    }
}

pub(super) struct MutationCollector<'a, 'b> {
    pub(super) graph: &'b mut ReachGraph<'a>,
}

impl<'a> Visit<'a> for MutationCollector<'a, '_> {
    fn visit_assignment_expression(&mut self, assign: &AssignmentExpression<'a>) {
        if let Some(root) = root_target_symbol(&assign.left, self.graph.scoping) {
            let (refs, hit) = self.graph.collect_expr(&assign.right);
            self.graph.add_edges(root, &refs, hit);
        }
        walk::walk_assignment_expression(self, assign);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let receiver = match call.callee.get_inner_expression() {
            Expression::StaticMemberExpression(m)
                if m.object.is_specific_id("Object") && m.property.name == "assign" =>
            {
                call.arguments
                    .first()
                    .and_then(|a| a.as_expression())
                    .and_then(|e| root_expr_symbol(e, self.graph.scoping))
            }
            Expression::StaticMemberExpression(m) => {
                root_expr_symbol(&m.object, self.graph.scoping)
            }
            Expression::ComputedMemberExpression(m) => {
                root_expr_symbol(&m.object, self.graph.scoping)
            }
            _ => None,
        };
        if let Some(sym) = receiver {
            let mut c = RefCollector::new(self.graph.scoping, &self.graph.bindings.namespaces);
            for arg in &call.arguments {
                c.visit_argument(arg);
            }
            self.graph.add_edges(sym, &c.refs, c.hit_ns);
        }
        walk::walk_call_expression(self, call);
    }
}
