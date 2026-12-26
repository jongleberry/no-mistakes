use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrayAssignmentTarget, AssignmentExpression, AssignmentTarget, AssignmentTargetMaybeDefault,
    AssignmentTargetProperty, BindingPattern, CallExpression, Expression, ForInStatement,
    ForOfStatement, ObjectAssignmentTarget, ObjectExpression, ObjectPropertyKind, Program,
    SimpleAssignmentTarget, UnaryExpression, UpdateExpression, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::operator::UnaryOperator;
use rustc_hash::{FxHashMap, FxHashSet};

mod roots;

use roots::{is_non_mutating_call, member_root_identifier, root_identifier};

pub(super) fn collect_mutated_objects(program: &Program<'_>) -> FxHashSet<String> {
    let mut collector = MutationCollector::default();
    collector.visit_program(program);
    collector.propagate()
}

#[derive(Default)]
struct MutationCollector {
    mutated: FxHashSet<String>,
    aliases: FxHashMap<String, Vec<String>>,
}

impl MutationCollector {
    fn mark_mutated(&mut self, name: &str) {
        self.mutated.insert(name.to_string());
    }

    fn mark_member_root(&mut self, expr: &Expression<'_>) {
        if let Some(root) = member_root_identifier(expr) {
            self.mark_mutated(root);
        }
    }

    fn mark_root(&mut self, expr: &Expression<'_>) {
        if let Some(root) = root_identifier(expr) {
            self.mark_mutated(root);
        }
    }

    fn add_alias(&mut self, left: &str, right: &str) {
        if left == right {
            return;
        }
        self.aliases
            .entry(left.to_string())
            .or_default()
            .push(right.to_string());
        self.aliases
            .entry(right.to_string())
            .or_default()
            .push(left.to_string());
    }

    fn record_object_aliases(&mut self, lhs: &str, object: &ObjectExpression<'_>) {
        for entry in &object.properties {
            let expr = match entry {
                ObjectPropertyKind::SpreadProperty(spread) => &spread.argument,
                ObjectPropertyKind::ObjectProperty(prop) => &prop.value,
                ObjectPropertyKind::MethodProperty(_) => continue,
            };
            if let Some(rhs) = root_identifier(expr) {
                self.add_alias(lhs, rhs);
            }
        }
    }

    fn visit_target(&mut self, target: &AssignmentTarget<'_>) {
        match target {
            AssignmentTarget::StaticMemberExpression(m) => self.mark_root(&m.object),
            AssignmentTarget::ComputedMemberExpression(m) => self.mark_root(&m.object),
            AssignmentTarget::PrivateFieldExpression(m) => self.mark_root(&m.object),
            AssignmentTarget::TSAsExpression(e) => self.mark_member_root(&e.expression),
            AssignmentTarget::TSSatisfiesExpression(e) => self.mark_member_root(&e.expression),
            AssignmentTarget::TSNonNullExpression(e) => self.mark_member_root(&e.expression),
            AssignmentTarget::TSTypeAssertion(e) => self.mark_member_root(&e.expression),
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
    fn propagate(mut self) -> FxHashSet<String> {
        let mut queue: Vec<String> = self.mutated.iter().cloned().collect();
        while let Some(name) = queue.pop() {
            for neighbor in self.aliases.get(&name).into_iter().flatten() {
                if self.mutated.insert(neighbor.clone()) {
                    queue.push(neighbor.clone());
                }
            }
        }
        self.mutated
    }
}

impl<'a> Visit<'a> for MutationCollector {
    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'a>) {
        if let (BindingPattern::BindingIdentifier(lhs), Some(init)) = (&decl.id, &decl.init) {
            match unwrap_ts_wrappers(init) {
                Expression::Identifier(rhs) => self.add_alias(lhs.name.as_str(), rhs.name.as_str()),
                Expression::ObjectExpression(obj) => {
                    self.record_object_aliases(lhs.name.as_str(), obj);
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
                self.add_alias(lhs.name.as_str(), rhs.name.as_str());
            }
        }
        walk::walk_assignment_expression(self, assign);
    }
    fn visit_update_expression(&mut self, update: &UpdateExpression<'a>) {
        match &update.argument {
            SimpleAssignmentTarget::StaticMemberExpression(m) => self.mark_root(&m.object),
            SimpleAssignmentTarget::ComputedMemberExpression(m) => self.mark_root(&m.object),
            SimpleAssignmentTarget::PrivateFieldExpression(m) => self.mark_root(&m.object),
            SimpleAssignmentTarget::TSAsExpression(e) => self.mark_member_root(&e.expression),
            SimpleAssignmentTarget::TSSatisfiesExpression(e) => {
                self.mark_member_root(&e.expression);
            }
            SimpleAssignmentTarget::TSNonNullExpression(e) => self.mark_member_root(&e.expression),
            SimpleAssignmentTarget::TSTypeAssertion(e) => self.mark_member_root(&e.expression),
            SimpleAssignmentTarget::AssignmentTargetIdentifier(_) => {}
        }
        walk::walk_update_expression(self, update);
    }
    fn visit_unary_expression(&mut self, unary: &UnaryExpression<'a>) {
        if unary.operator == UnaryOperator::Delete {
            self.mark_member_root(&unary.argument);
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
        self.mark_member_root(callee);
        if !is_non_mutating_call(callee) {
            for arg in &call.arguments {
                if let Some(expr) = arg.as_expression() {
                    self.mark_root(expr);
                }
            }
        }
        walk::walk_call_expression(self, call);
    }
}
