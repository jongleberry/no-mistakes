//! Note each use of a query object.

use super::{Object, Use, Uses};
use crate::fx::FxHashMap;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Argument, AssignmentExpression, AssignmentOperator, AssignmentTarget, BindingIdentifier,
    CallExpression, Expression, IdentifierReference, SimpleAssignmentTarget,
    StaticMemberExpression, UnaryExpression, VariableDeclaration,
};
use oxc_ast::AstKind;
use oxc_ast_visit::{walk, Visit};
use oxc_span::GetSpan;
use oxc_syntax::scope::{ScopeFlags, ScopeId};
use std::cell::Cell;

fn name<'b>(expression: &'b Expression<'_>) -> Option<&'b str> {
    match unwrap_ts_wrappers(expression) {
        Expression::Identifier(name) => Some(name.name.as_str()),
        _ => None,
    }
}

impl<'a> Visit<'a> for Uses<'_> {
    fn enter_node(&mut self, kind: AstKind<'a>) {
        let start = kind.span().start;
        match kind {
            AstKind::Function(_) | AstKind::ArrowFunctionExpression(_) => {
                self.functions.push(start + 1);
            }
            _ if is_loop(kind) => self.loops.push(start),
            _ => {}
        }
    }

    fn leave_node(&mut self, kind: AstKind<'a>) {
        match kind {
            AstKind::Function(_) | AstKind::ArrowFunctionExpression(_) => {
                self.functions.pop();
            }
            _ if is_loop(kind) => {
                self.loops.pop();
            }
            _ => {}
        }
    }

    fn enter_scope(&mut self, _: ScopeFlags, _: &Cell<Option<ScopeId>>) {
        let id = self.next_scope;
        self.next_scope += 1;
        if let Some(&(parent, _)) = self.scopes.last() {
            self.parents.insert(id, parent);
        }
        self.scopes.push((id, FxHashMap::default()));
    }

    fn leave_scope(&mut self) {
        if let Some((id, bindings)) = self.scopes.pop() {
            self.close_scope(id, bindings);
        }
    }

    fn visit_binding_identifier(&mut self, identifier: &BindingIdentifier<'a>) {
        if let Some((_, scope)) = self.scopes.last_mut() {
            scope.insert(identifier.name.to_string(), None);
        }
    }

    fn visit_variable_declaration(&mut self, declaration: &VariableDeclaration<'a>) {
        walk::walk_variable_declaration(self, declaration);
        if !declaration.kind.is_lexical() {
            return;
        }
        for declarator in &declaration.declarations {
            let (Some(name), Some(Expression::ObjectExpression(_))) = (
                declarator.id.get_binding_identifier(),
                declarator.init.as_ref().map(unwrap_ts_wrappers),
            ) else {
                continue;
            };
            let object = Object {
                place: self.place(),
                ..Object::default()
            };
            if let Some((_, scope)) = self.scopes.last_mut() {
                scope.insert(name.name.to_string(), Some(self.objects.len()));
                self.objects.push(object);
            }
        }
    }

    fn visit_identifier_reference(&mut self, name: &IdentifierReference<'a>) {
        self.note(name.name.as_str(), Use::Seen);
    }

    fn visit_static_member_expression(&mut self, member: &StaticMemberExpression<'a>) {
        walk::walk_static_member_expression(self, member);
        if let Some(name) = name(&member.object) {
            self.note(name, Use::Harmless);
        }
    }

    /// `request.text = …` and `request.text += …`, which the walk follows.
    fn visit_assignment_expression(&mut self, assignment: &AssignmentExpression<'a>) {
        if let AssignmentTarget::StaticMemberExpression(member) = &assignment.left {
            if let Some(name) = name(&member.object).filter(|_| member.property.name == "text") {
                self.visit_expression(&assignment.right);
                let place = self.place();
                let write = match assignment.operator {
                    AssignmentOperator::Addition => Use::Append(place),
                    _ => Use::Replace(place),
                };
                self.note(name, write);
                return;
            }
        }
        walk::walk_assignment_expression(self, assignment);
    }

    /// Any other write to the name, to its `text`, or to a member that is computed.
    fn visit_simple_assignment_target(&mut self, target: &SimpleAssignmentTarget<'a>) {
        walk::walk_simple_assignment_target(self, target);
        let written = match target {
            SimpleAssignmentTarget::AssignmentTargetIdentifier(name) => Some(name.name.as_str()),
            SimpleAssignmentTarget::StaticMemberExpression(member)
                if member.property.name == "text" =>
            {
                name(&member.object)
            }
            SimpleAssignmentTarget::ComputedMemberExpression(member) => name(&member.object),
            _ => None,
        };
        if let Some(name) = written {
            self.note(name, Use::Changed);
        }
    }

    fn visit_unary_expression(&mut self, unary: &UnaryExpression<'a>) {
        walk::walk_unary_expression(self, unary);
        if let Some(member) = unary.argument.get_member_expr() {
            if let Some(name) = name(member.object()).filter(|_| unary.operator.is_delete()) {
                self.note(name, Use::Changed);
            }
        }
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        walk::walk_call_expression(self, call);
        if call.callee.is_specific_member_access("Object", "assign") {
            if let Some(name) = call
                .arguments
                .first()
                .and_then(Argument::as_expression)
                .and_then(name)
            {
                self.note(name, Use::Changed);
            }
        }
        let span = (call.span.start, call.span.end);
        let Some(&sql_index) = self.executors.get(&span) else {
            return;
        };
        let Some(argument) = call
            .arguments
            .get(sql_index)
            .and_then(Argument::as_expression)
        else {
            return;
        };
        self.note_query(argument, span);
    }
}

fn is_loop(kind: AstKind<'_>) -> bool {
    matches!(
        kind,
        AstKind::ForStatement(_)
            | AstKind::ForInStatement(_)
            | AstKind::ForOfStatement(_)
            | AstKind::WhileStatement(_)
            | AstKind::DoWhileStatement(_)
    )
}
