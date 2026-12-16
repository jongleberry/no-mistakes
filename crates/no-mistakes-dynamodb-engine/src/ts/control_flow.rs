use crate::control_flow_shared::has_any;

pub(super) fn post_filter(text: &str) -> bool {
    has_any(
        text,
        &[
            ".Items?.filter(",
            ".Items.filter(",
            "items.filter(",
            "rows.filter(",
        ],
    )
}

use super::const_scope::unwrap_call_start;
use super::literals::{prop_key_name, unwrap_ast};
use crate::flow_index::{Binding, FlowIndex};
use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, BindingPattern, CallExpression, Expression,
    ObjectExpression, ObjectPropertyKind, Statement, VariableDeclarator,
};

impl FlowIndex {
    // An outer break stops this child but cannot resume its parent.
    // A label on a plain block still falls through inside the loop.
    pub(super) fn exits(&self, stmt: &Statement<'_>, enclosing: bool) -> bool {
        match stmt {
            Statement::BreakStatement(b) => match &b.label {
                None => self.switch_loop != self.current,
                Some(label) => self
                    .labels
                    .iter()
                    .rev()
                    .find(|(id, _)| id == label.name.as_str())
                    .is_some_and(|(_, key)| {
                        Some(*key) == self.current || (enclosing && self.loops.contains_key(key))
                    }),
            },
            Statement::ReturnStatement(_) => true,
            Statement::BlockStatement(block) => block
                .body
                .last()
                .is_some_and(|stmt| self.exits(stmt, enclosing)),
            _ => false,
        }
    }

    pub(super) fn visit_exit_block(&mut self, block: &oxc_ast::ast::BlockStatement<'_>) {
        let exits = block.body.last().is_some_and(|last| self.exits(last, true));
        self.with_exit(exits, |flow| {
            oxc_ast_visit::walk::walk_block_statement(flow, block);
            if let Some(Statement::BreakStatement(stmt)) = block.body.last().filter(|_| exits) {
                let target = match &stmt.label {
                    Some(label) => flow
                        .labels
                        .iter()
                        .rev()
                        .find(|(id, _)| id == label.name.as_str())
                        .map(|(_, key)| *key),
                    None => flow.current,
                };
                flow.record_break(target);
            }
        });
    }

    pub(super) fn for_of_loop(&mut self, stmt: &oxc_ast::ast::ForOfStatement<'_>) {
        self.push();
        let outer = self.enter_loop(stmt.span.start as usize);
        use oxc_ast_visit::Visit;
        self.visit_for_statement_left(&stmt.left);
        self.visit_expression(&stmt.right);
        self.record_chunk_binding(&stmt.left);
        self.visit_statement(&stmt.body);
        self.finish_loop(&stmt.body, None, None);
        self.pop();
        if matches!(unwrap_ast(&stmt.right), Expression::ArrayExpression(a)
            if a.elements.iter().any(|item| !matches!(item, oxc_ast::ast::ArrayExpressionElement::SpreadElement(_))))
        {
            let first = match &stmt.body {
                Statement::BlockStatement(block) => block.body.first(),
                statement => Some(statement),
            };
            let guaranteed = first.and_then(|statement| {
                let Statement::ExpressionStatement(e) = statement else {
                    return None;
                };
                let Expression::AssignmentExpression(a) = unwrap_ast(&e.expression) else {
                    return None;
                };
                a.left.get_identifier_name()
            });
            self.complete_child(guaranteed);
        }
        self.current = outer;
    }

    fn binding_source(&mut self, expr: &Expression<'_>) -> Option<usize> {
        let Expression::NewExpression(command) = unwrap_ast(expr) else {
            return unwrap_call_start(expr).map(|start| start as usize);
        };
        let Expression::ObjectExpression(input) = command.arguments.first()?.as_expression()?
        else {
            return None;
        };
        for entry in &input.properties {
            let ObjectPropertyKind::ObjectProperty(prop) = entry else {
                continue;
            };
            if prop_key_name(&prop.key).as_deref() == Some("ExclusiveStartKey") {
                if let Expression::Identifier(id) = unwrap_ast(&prop.value) {
                    let key = command.span.start as usize;
                    self.calls.entry(key).or_default().cursor =
                        Some(self.request(id.name.as_str()));
                    return Some(key);
                }
            }
        }
        None
    }

    fn value(&mut self, expr: &Expression<'_>) -> Option<Binding> {
        match unwrap_ast(expr) {
            Expression::Identifier(id) => self.binding(id.name.as_str()),
            Expression::StaticMemberExpression(m) => {
                let Expression::Identifier(id) = unwrap_ast(&m.object) else {
                    return None;
                };
                self.field(id.name.as_str(), m.property.name.as_str())
            }
            _ => self.binding_source(expr).map(Binding::Call),
        }
    }

    pub(super) fn declare_response(&mut self, decl: &VariableDeclarator<'_>) {
        let value = decl.init.as_ref().and_then(|expr| self.value(expr));
        let alias = decl
            .init
            .as_ref()
            .and_then(name)
            .map(|id| self.request(&id));
        for id in decl.id.get_binding_identifiers() {
            self.declare(id.name.as_str(), id.span.start as usize);
            self.bind_value(id.name.to_string(), None);
        }
        match (&decl.id, value) {
            (BindingPattern::ObjectPattern(pattern), Some(Binding::Call(key))) => {
                for property in &pattern.properties {
                    if let Some(field) = prop_key_name(&property.key) {
                        self.observe_response_field(key, &field);
                        if let BindingPattern::BindingIdentifier(id) = &property.value {
                            let value = self.response_field(key, &field);
                            self.bind_declared_response(id.name.as_str(), value, None);
                        }
                    }
                }
            }
            (BindingPattern::BindingIdentifier(id), _) => {
                self.bind_declared_response(id.name.as_str(), value, alias.as_ref())
            }
            _ => {}
        }
    }

    pub(super) fn assign_response(&mut self, expr: &AssignmentExpression<'_>) {
        let AssignmentTarget::AssignmentTargetIdentifier(target) = &expr.left else {
            if let AssignmentTarget::StaticMemberExpression(member) = &expr.left {
                if let Expression::Identifier(id) = &member.object {
                    self.write(id.name.as_str());
                }
            }
            return;
        };
        let alias = name(&expr.right);
        let value = self.value(&expr.right);
        self.record_assignment(target.name.as_str(), value, alias.as_deref());
        // Overlay writes in conditional scopes so they cannot replace the binding on other paths.
        self.bind_value(target.name.to_string(), value);
    }
}

pub(super) fn command_input<'a>(call: &'a CallExpression<'a>) -> Option<&'a ObjectExpression<'a>> {
    let arg = call.arguments.first()?.as_expression()?;
    let input = match unwrap_ast(arg) {
        Expression::NewExpression(new) => new.arguments.first()?.as_expression()?,
        other => other,
    };
    match unwrap_ast(input) {
        Expression::ObjectExpression(obj) => Some(obj),
        _ => None,
    }
}

pub(super) fn name(expr: &Expression<'_>) -> Option<String> {
    match unwrap_ast(expr) {
        Expression::Identifier(id) => Some(id.name.to_string()),
        _ => None,
    }
}
