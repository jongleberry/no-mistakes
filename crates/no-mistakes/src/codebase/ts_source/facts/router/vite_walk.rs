use super::vite_bindings::resolve_ref;
use super::vite_reach::{ReachGraph, RefCollector};
use super::vite_require::is_unshadowed_remix_require;
use crate::fx::FxHashSet;
use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, BindingIdentifier, BindingPattern, CallExpression,
    Expression, Function, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::{ScopeFlags, Scoping, SymbolId};

struct BindingIds(Vec<SymbolId>);

impl<'a> Visit<'a> for BindingIds {
    fn visit_binding_identifier(&mut self, id: &BindingIdentifier<'a>) {
        if let Some(sym) = id.symbol_id.get() {
            self.0.push(sym);
        }
    }
}

fn collect_binding_ids(pat: &BindingPattern<'_>) -> Vec<SymbolId> {
    let mut ids = BindingIds(Vec::new());
    ids.visit_binding_pattern(pat);
    ids.0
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

pub(super) struct EdgeCollector<'a, 'b> {
    pub(super) graph: &'b mut ReachGraph<'a>,
}

impl<'a> Visit<'a> for EdgeCollector<'a, '_> {
    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'a>) {
        if let Some(init) = &decl.init {
            if is_unshadowed_remix_require(init, self.graph.scoping) {
                if let BindingPattern::ObjectPattern(obj) = &decl.id {
                    let empty = FxHashSet::default();
                    for prop in &obj.properties {
                        if prop.key.is_specific_static_name("vitePlugin")
                            || prop.key.static_name().is_none()
                        {
                            for id in collect_binding_ids(&prop.value) {
                                self.graph.add_edges(id, &empty, true);
                            }
                        }
                    }
                    if let Some(rest) = &obj.rest {
                        for id in collect_binding_ids(&rest.argument) {
                            self.graph.add_edges(id, &empty, true);
                        }
                    }
                    walk::walk_variable_declarator(self, decl);
                    return;
                }
            }
            let ids = collect_binding_ids(&decl.id);
            if !ids.is_empty() {
                let (refs, hit) = self.graph.collect_expr(init);
                for id in ids {
                    self.graph.add_edges(id, &refs, hit);
                }
            }
        }
        walk::walk_variable_declarator(self, decl);
    }

    fn visit_function(&mut self, f: &Function<'a>, flags: ScopeFlags) {
        if let Some(id) = f.id.as_ref().and_then(|b| b.symbol_id.get()) {
            let mut c = RefCollector::new(self.graph.scoping, &self.graph.bindings.namespaces);
            c.visit_function(f, ScopeFlags::empty());
            self.graph.add_edges(id, &c.refs, c.hit_ns);
        }
        walk::walk_function(self, f, flags);
    }

    fn visit_assignment_expression(&mut self, assign: &AssignmentExpression<'a>) {
        if let Some(root) = root_target_symbol(&assign.left, self.graph.scoping) {
            let (refs, hit) = self.graph.collect_expr(&assign.right);
            self.graph.add_edges(root, &refs, hit);
        }
        walk::walk_assignment_expression(self, assign);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let callee = call.callee.get_inner_expression();
        let receiver = match callee {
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
        } else if let Expression::Identifier(id) = callee {
            if let Some(callee_sym) = resolve_ref(self.graph.scoping, id) {
                if !self.graph.bindings.named.contains(&callee_sym)
                    && !self.graph.bindings.namespaces.contains(&callee_sym)
                {
                    let refs = FxHashSet::from_iter([callee_sym]);
                    for arg in &call.arguments {
                        if let Some(arg_sym) = arg
                            .as_expression()
                            .and_then(|e| root_expr_symbol(e, self.graph.scoping))
                        {
                            self.graph.add_edges(arg_sym, &refs, false);
                        }
                    }
                }
            }
        }
        walk::walk_call_expression(self, call);
    }
}
