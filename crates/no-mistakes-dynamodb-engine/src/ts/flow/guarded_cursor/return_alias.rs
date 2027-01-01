use super::unwrap_ast;
use crate::flow_index::{Binding, FlowIndex};
use oxc_ast::ast::{BindingPattern, Expression, ObjectPropertyKind, Statement};

fn is_alias(expr: &Expression<'_>, alias: &str) -> bool {
    matches!(unwrap_ast(expr), Expression::Identifier(id) if id.name == alias)
}

impl FlowIndex {
    // A fresh local receives the key, or a value built from it, when the key is
    // present and stays undefined otherwise.
    // Limit the proof to an immediately returned projection with no intervening effects.
    pub(super) fn guarded_return_alias(&mut self, statements: &[Statement<'_>]) -> Option<u32> {
        let [Statement::VariableDeclaration(decl), Statement::IfStatement(branch), Statement::ReturnStatement(ret)] =
            statements
        else {
            return None;
        };
        let [item] = decl.declarations.as_slice() else {
            return None;
        };
        let BindingPattern::BindingIdentifier(alias) = &item.id else {
            return None;
        };
        if decl.kind != oxc_ast::ast::VariableDeclarationKind::Let
            || item.init.is_some()
            || branch.alternate.is_some()
        {
            return None;
        }
        let consequent = match &branch.consequent {
            Statement::BlockStatement(block) => match block.body.as_slice() {
                [only] => only,
                _ => return None,
            },
            other => other,
        };
        let Statement::ExpressionStatement(assignment) = consequent else {
            return None;
        };
        let Expression::AssignmentExpression(assignment) = unwrap_ast(&assignment.expression)
        else {
            return None;
        };
        let (call, true) = self.presence_test(&branch.test)? else {
            return None;
        };
        if !assignment.operator.is_assign()
            || assignment.left.get_identifier_name()? != alias.name.as_str()
        {
            return None;
        }

        let Expression::ObjectExpression(projection) = unwrap_ast(ret.argument.as_ref()?) else {
            return None;
        };
        if !projection.properties.iter().all(|entry| {
            if let ObjectPropertyKind::SpreadProperty(spread) = entry {
                return super::super::returns::spread_alias(&spread.argument)
                    .is_some_and(|test| is_alias(test, alias.name.as_str()));
            }
            let ObjectPropertyKind::ObjectProperty(prop) = entry else {
                return false;
            };
            !prop.key.is_computed()
                && match unwrap_ast(&prop.value) {
                    Expression::Identifier(id) => id.name == alias.name,
                    Expression::StaticMemberExpression(member) => {
                        member.object.get_identifier_reference().is_some_and(|id| {
                            self.binding(id.name.as_str()) == Some(Binding::Call(call))
                        }) && member.property.name == "Items"
                    }
                    Expression::ConditionalExpression(expr) => {
                        is_alias(&expr.test, alias.name.as_str())
                            && is_alias(&expr.consequent, alias.name.as_str())
                            && self.absence_literal(&expr.alternate)
                    }
                    value => value.is_literal(),
                }
        }) {
            return None;
        }

        // The assigned value may encode the key, but must carry this one.
        let keys = self.carried(&assignment.right);
        if !keys.iter().any(|key| key.whole)
            || keys
                .iter()
                .any(|key| key.call != call || key.possibly_stripped)
        {
            return None;
        }
        let cursor = self.ts_response_field(call, "LastEvaluatedKey")?;
        self.bind_value(alias.name.to_string(), Some(cursor));
        self.returnable_cursor_aliases
            .insert(alias.span.start, None);
        Some(alias.span.start)
    }
}
