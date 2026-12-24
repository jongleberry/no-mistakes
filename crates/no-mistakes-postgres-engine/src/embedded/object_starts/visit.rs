//! Follow the constants of a file and note how each object is used.

use super::{KnownStart, Starts, Value};
use crate::fx::FxHashMap;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Argument, BindingIdentifier, CallExpression, Expression, IdentifierReference,
    SimpleAssignmentTarget, StaticMemberExpression, VariableDeclaration,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::{ScopeFlags, ScopeId};
use std::cell::Cell;

impl<'a> Visit<'a> for Starts<'_> {
    fn enter_scope(&mut self, _: ScopeFlags, _: &Cell<Option<ScopeId>>) {
        self.scopes.push(FxHashMap::default());
    }

    fn leave_scope(&mut self) {
        self.scopes.pop();
    }

    fn visit_binding_identifier(&mut self, identifier: &BindingIdentifier<'a>) {
        self.declare(identifier.name.as_str(), Value::Unknown);
    }

    fn visit_variable_declaration(&mut self, declaration: &VariableDeclaration<'a>) {
        walk::walk_variable_declaration(self, declaration);
        if !declaration.kind.is_const() {
            return;
        }
        for declarator in &declaration.declarations {
            let (Some(name), Some(init)) =
                (declarator.id.get_binding_identifier(), &declarator.init)
            else {
                continue;
            };
            // A second name for an object is not followed.
            if let Expression::ObjectExpression(_) = unwrap_ts_wrappers(init) {
                if let Some(text) = self.object(init) {
                    let value = Value::Object(text, name.span.start);
                    self.declare(name.name.as_str(), value);
                }
            } else if let Some(text) = self.text(init) {
                self.declare(name.name.as_str(), Value::Text(text));
            }
        }
    }

    fn visit_identifier_reference(&mut self, name: &IdentifierReference<'a>) {
        match self.lookup(name.name.as_str()) {
            Some(Value::Object(_, id)) => {
                let id = *id;
                self.uses.seen(id);
            }
            Some(_) => {}
            None => self.uses.unresolved(name.name.as_str()),
        }
    }

    fn visit_static_member_expression(&mut self, member: &StaticMemberExpression<'a>) {
        walk::walk_static_member_expression(self, member);
        if let Some(id) = self.object_id(&member.object) {
            self.uses.harmless(id);
        }
    }

    /// A written member may replace the `text` of a constant object.
    fn visit_simple_assignment_target(&mut self, target: &SimpleAssignmentTarget<'a>) {
        walk::walk_simple_assignment_target(self, target);
        let object = match target {
            SimpleAssignmentTarget::StaticMemberExpression(member)
                if member.property.name == "text" =>
            {
                &member.object
            }
            SimpleAssignmentTarget::ComputedMemberExpression(member) => &member.object,
            _ => return,
        };
        if let Some(id) = self.object_id(object) {
            self.uses.changed(id);
        }
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        walk::walk_call_expression(self, call);
        let Some(argument) = call.arguments.first().and_then(Argument::as_expression) else {
            return;
        };
        if call.callee.is_specific_member_access("Object", "assign") {
            if let Some(id) = self.object_id(argument) {
                self.uses.changed(id);
            }
            return;
        }
        let span = (call.span.start, call.span.end);
        let mut start = KnownStart::default();
        if let Some(object) = self.object(argument) {
            if !object.partial {
                start.complete.push(object.text.clone());
            }
            start.object = Some(object.text);
        }
        if matches!(
            unwrap_ts_wrappers(argument),
            Expression::ConditionalExpression(_)
        ) && self.arms(argument, &mut start.arms)
        {
            start.complete.clone_from(&start.arms);
        }
        if start != KnownStart::default() {
            self.note_named(argument, span);
            self.found.insert(span, start);
        }
    }
}
