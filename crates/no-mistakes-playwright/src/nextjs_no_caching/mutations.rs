use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, AssignmentTargetMaybeDefault, AssignmentTargetProperty,
    BindingPattern, CallExpression, Expression, ForInStatement, ForOfStatement,
    IdentifierReference, ObjectExpression, ObjectPropertyKind, Program, SimpleAssignmentTarget,
    UnaryExpression, UpdateExpression, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::{Scoping, SemanticBuilder, SymbolId};
use oxc_syntax::operator::UnaryOperator;
use rustc_hash::FxHashSet;

mod roots;

use roots::{is_non_mutating_call, member_root, root_ident, symbol_for_ref, RefEdges};

pub(super) fn collect_mutated_objects(program: &Program<'_>) -> FxHashSet<u32> {
    let built = SemanticBuilder::new().build(program);
    let scoping = built.semantic.scoping();
    let mut collector = MutationCollector {
        scoping,
        shallow: FxHashSet::default(),
        deep: FxHashSet::default(),
        edges: RefEdges::default(),
    };
    collector.visit_program(program);
    collector
        .edges
        .propagate(scoping, collector.shallow, collector.deep)
}

struct MutationCollector<'s> {
    scoping: &'s Scoping,
    shallow: FxHashSet<SymbolId>,
    deep: FxHashSet<SymbolId>,
    edges: RefEdges,
}

impl MutationCollector<'_> {
    fn mark_ref(&mut self, id: &IdentifierReference<'_>, deep: bool) {
        let Some(sym) = symbol_for_ref(self.scoping, id) else {
            return;
        };
        if deep {
            self.deep.insert(sym);
        } else {
            self.shallow.insert(sym);
        }
    }
    fn mark_member(&mut self, expr: &Expression<'_>) {
        if let Some(root) = member_root(expr) {
            self.mark_ref(root.ident, root.deep);
        }
    }
    fn mark_member_object(&mut self, obj: &Expression<'_>) {
        if let Some(root) = member_root(obj) {
            self.mark_ref(root.ident, true);
        } else if let Some(id) = root_ident(obj) {
            self.mark_ref(id, false);
        }
    }
    fn record_object_refs(&mut self, lhs: SymbolId, object: &ObjectExpression<'_>) {
        for entry in &object.properties {
            let (spread, expr) = match entry {
                ObjectPropertyKind::SpreadProperty(s) => (true, &s.argument),
                ObjectPropertyKind::ObjectProperty(p) => (false, &p.value),
                ObjectPropertyKind::MethodProperty(_) => continue,
            };
            let Some(sym) = root_ident(expr).and_then(|id| symbol_for_ref(self.scoping, id)) else {
                continue;
            };
            if spread {
                self.edges.add_spread_copy(lhs, sym);
            } else {
                self.edges.add_nested_ref(lhs, sym);
            }
        }
    }
    fn visit_target(&mut self, target: &AssignmentTarget<'_>) {
        if let Some(simple) = target.as_simple_assignment_target() {
            self.visit_simple_target(simple);
        } else if let AssignmentTarget::ObjectAssignmentTarget(obj) = target {
            for prop in &obj.properties {
                if let AssignmentTargetProperty::AssignmentTargetPropertyProperty(p) = prop {
                    self.visit_maybe_default(&p.binding);
                }
            }
            if let Some(rest) = &obj.rest {
                self.visit_target(&rest.target);
            }
        } else if let AssignmentTarget::ArrayAssignmentTarget(arr) = target {
            for element in &arr.elements {
                if let Some(element) = element.as_assignment_target_maybe_default() {
                    self.visit_maybe_default(element);
                }
            }
            if let Some(rest) = &arr.rest {
                self.visit_target(&rest.target);
            }
        }
    }
    fn visit_simple_target(&mut self, target: &SimpleAssignmentTarget<'_>) {
        match target {
            SimpleAssignmentTarget::StaticMemberExpression(m) => {
                self.mark_member_object(&m.object);
            }
            SimpleAssignmentTarget::ComputedMemberExpression(m) => {
                self.mark_member_object(&m.object);
            }
            SimpleAssignmentTarget::PrivateFieldExpression(m) => {
                self.mark_member_object(&m.object);
            }
            SimpleAssignmentTarget::TSAsExpression(e) => self.mark_member(&e.expression),
            SimpleAssignmentTarget::TSSatisfiesExpression(e) => self.mark_member(&e.expression),
            SimpleAssignmentTarget::TSNonNullExpression(e) => self.mark_member(&e.expression),
            SimpleAssignmentTarget::TSTypeAssertion(e) => self.mark_member(&e.expression),
            SimpleAssignmentTarget::AssignmentTargetIdentifier(_) => {}
        }
    }
    fn visit_maybe_default(&mut self, target: &AssignmentTargetMaybeDefault<'_>) {
        match target {
            AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(inner) => {
                self.visit_target(&inner.binding);
            }
            other => {
                if let Some(inner) = other.as_assignment_target() {
                    self.visit_target(inner);
                }
            }
        }
    }
}

impl<'a> Visit<'a> for MutationCollector<'_> {
    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'a>) {
        if let Some(init) = &decl.init {
            match (&decl.id, unwrap_ts_wrappers(init)) {
                (BindingPattern::BindingIdentifier(lhs), Expression::ObjectExpression(obj)) => {
                    if let Some(lhs_sym) = lhs.symbol_id.get() {
                        self.record_object_refs(lhs_sym, obj);
                    }
                }
                (BindingPattern::BindingIdentifier(lhs), _) => {
                    if let Some(lhs_sym) = lhs.symbol_id.get() {
                        self.edges.add_rhs_ref(self.scoping, lhs_sym, init);
                    }
                }
                (pattern, _) => self.edges.add_pattern_refs(self.scoping, pattern, init),
            }
        }
        walk::walk_variable_declarator(self, decl);
    }
    fn visit_assignment_expression(&mut self, assign: &AssignmentExpression<'a>) {
        self.visit_target(&assign.left);
        if let AssignmentTarget::AssignmentTargetIdentifier(lhs) = &assign.left {
            if let Some(l) = symbol_for_ref(self.scoping, lhs) {
                self.edges.add_rhs_ref(self.scoping, l, &assign.right);
            }
        }
        walk::walk_assignment_expression(self, assign);
    }
    fn visit_update_expression(&mut self, update: &UpdateExpression<'a>) {
        self.visit_simple_target(&update.argument);
        walk::walk_update_expression(self, update);
    }
    fn visit_unary_expression(&mut self, unary: &UnaryExpression<'a>) {
        if unary.operator == UnaryOperator::Delete {
            self.mark_member(&unary.argument);
        }
        walk::walk_unary_expression(self, unary);
    }
    fn visit_for_in_statement(&mut self, stmt: &ForInStatement<'a>) {
        if let Some(target) = stmt.left.as_assignment_target() {
            self.visit_target(target);
        }
        walk::walk_for_in_statement(self, stmt);
    }
    fn visit_for_of_statement(&mut self, stmt: &ForOfStatement<'a>) {
        if let Some(target) = stmt.left.as_assignment_target() {
            self.visit_target(target);
        }
        walk::walk_for_of_statement(self, stmt);
    }
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let callee = unwrap_ts_wrappers(&call.callee);
        self.mark_member(callee);
        if !is_non_mutating_call(callee) {
            for arg in &call.arguments {
                if let Some(id) = arg.as_expression().and_then(root_ident) {
                    self.mark_ref(id, true);
                }
            }
        }
        walk::walk_call_expression(self, call);
    }
}
