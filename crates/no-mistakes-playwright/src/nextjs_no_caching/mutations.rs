use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrayAssignmentTarget, AssignmentExpression, AssignmentTarget, AssignmentTargetMaybeDefault,
    AssignmentTargetProperty, BindingPattern, CallExpression, Expression, ForInStatement,
    ForOfStatement, ObjectAssignmentTarget, ObjectExpression, ObjectPropertyKind, Program,
    SimpleAssignmentTarget, UnaryExpression, UpdateExpression, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::operator::UnaryOperator;
use rustc_hash::FxHashSet;

mod roots;

use roots::{is_non_mutating_call, member_root, root_identifier, RefEdges};

pub(super) fn collect_mutated_objects(program: &Program<'_>) -> FxHashSet<String> {
    let mut collector = MutationCollector::default();
    collector.visit_program(program);
    collector.edges.propagate(collector.shallow, collector.deep)
}

#[derive(Default)]
struct MutationCollector {
    shallow: FxHashSet<String>,
    deep: FxHashSet<String>,
    edges: RefEdges,
}

impl MutationCollector {
    fn mark(&mut self, name: &str, deep: bool) {
        if deep {
            self.deep.insert(name.to_string());
        } else {
            self.shallow.insert(name.to_string());
        }
    }
    fn mark_member(&mut self, expr: &Expression<'_>) {
        if let Some(root) = member_root(expr) {
            self.mark(root.name, root.deep);
        }
    }
    fn mark_member_object(&mut self, obj: &Expression<'_>) {
        if let Some(root) = member_root(obj) {
            self.mark(root.name, true);
        } else if let Some(name) = root_identifier(obj) {
            self.mark(name, false);
        }
    }
    fn record_object_refs(&mut self, lhs: &str, object: &ObjectExpression<'_>) {
        for entry in &object.properties {
            match entry {
                ObjectPropertyKind::SpreadProperty(spread) => {
                    if let Some(rhs) = root_identifier(&spread.argument) {
                        self.edges.add_spread_copy(lhs, rhs);
                    }
                }
                ObjectPropertyKind::ObjectProperty(prop) => {
                    if let Some(rhs) = root_identifier(&prop.value) {
                        self.edges.add_nested_ref(lhs, rhs);
                    }
                }
                ObjectPropertyKind::MethodProperty(_) => {}
            }
        }
    }
    fn visit_target(&mut self, target: &AssignmentTarget<'_>) {
        match target {
            AssignmentTarget::StaticMemberExpression(m) => self.mark_member_object(&m.object),
            AssignmentTarget::ComputedMemberExpression(m) => self.mark_member_object(&m.object),
            AssignmentTarget::PrivateFieldExpression(m) => self.mark_member_object(&m.object),
            AssignmentTarget::TSAsExpression(e) => self.mark_member(&e.expression),
            AssignmentTarget::TSSatisfiesExpression(e) => self.mark_member(&e.expression),
            AssignmentTarget::TSNonNullExpression(e) => self.mark_member(&e.expression),
            AssignmentTarget::TSTypeAssertion(e) => self.mark_member(&e.expression),
            AssignmentTarget::ObjectAssignmentTarget(obj) => self.visit_object_target(obj),
            AssignmentTarget::ArrayAssignmentTarget(arr) => self.visit_array_target(arr),
            AssignmentTarget::AssignmentTargetIdentifier(_) => {}
        }
    }
    fn visit_object_target(&mut self, target: &ObjectAssignmentTarget<'_>) {
        for prop in &target.properties {
            if let AssignmentTargetProperty::AssignmentTargetPropertyProperty(p) = prop {
                self.visit_maybe_default(&p.binding);
            }
        }
        if let Some(rest) = &target.rest {
            self.visit_target(&rest.target);
        }
    }
    fn visit_array_target(&mut self, target: &ArrayAssignmentTarget<'_>) {
        for element in &target.elements {
            if let Some(element) = element.as_assignment_target_maybe_default() {
                self.visit_maybe_default(element);
            }
        }
        if let Some(rest) = &target.rest {
            self.visit_target(&rest.target);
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

impl<'a> Visit<'a> for MutationCollector {
    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'a>) {
        if let (BindingPattern::BindingIdentifier(lhs), Some(init)) = (&decl.id, &decl.init) {
            match unwrap_ts_wrappers(init) {
                Expression::Identifier(rhs) => {
                    self.edges.add_alias(lhs.name.as_str(), rhs.name.as_str());
                }
                Expression::ObjectExpression(obj) => {
                    self.record_object_refs(lhs.name.as_str(), obj);
                }
                _ => {}
            }
        }
        walk::walk_variable_declarator(self, decl);
    }
    fn visit_assignment_expression(&mut self, assign: &AssignmentExpression<'a>) {
        self.visit_target(&assign.left);
        if let AssignmentTarget::AssignmentTargetIdentifier(lhs) = &assign.left {
            if let Expression::Identifier(rhs) = unwrap_ts_wrappers(&assign.right) {
                self.edges.add_alias(lhs.name.as_str(), rhs.name.as_str());
            }
        }
        walk::walk_assignment_expression(self, assign);
    }
    fn visit_update_expression(&mut self, update: &UpdateExpression<'a>) {
        match &update.argument {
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
                if let Some(name) = arg.as_expression().and_then(root_identifier) {
                    self.mark(name, true);
                }
            }
        }
        walk::walk_call_expression(self, call);
    }
}
