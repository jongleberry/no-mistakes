use super::{string_literal, Accessor, KeyVisitor};
use oxc_ast::ast::*;

impl<'a> KeyVisitor<'a, '_> {
    pub(super) fn callee(&self, expression: &Expression<'a>) -> Option<Accessor> {
        match expression.get_inner_expression() {
            Expression::Identifier(identifier) => self.bindings.identifier(identifier),
            Expression::StaticMemberExpression(member) => self
                .bindings
                .member(&member.object, member.property.name.as_str()),
            Expression::ComputedMemberExpression(member) => self
                .bindings
                .member(&member.object, string_literal(&member.expression)?),
            _ => None,
        }
    }

    pub(super) fn call(&mut self, accessor: Accessor, call: &CallExpression<'a>) {
        let observation = self.uses.accessors.entry(accessor).or_default();
        match call
            .arguments
            .first()
            .and_then(Argument::as_expression)
            .and_then(key_argument)
        {
            Some(key) if self.index.keys.contains(key) => {
                observation.keys.insert(key.to_owned());
            }
            Some(_) => {}
            None => observation.dynamic = true,
        }
    }
}

fn key_argument<'a>(expression: &'a Expression<'_>) -> Option<&'a str> {
    let Expression::ObjectExpression(object) = expression.get_inner_expression() else {
        return string_literal(expression);
    };
    let mut id = None;
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            // A spread may overwrite a previous id.
            id = None;
            continue;
        };
        match property.key.static_name() {
            Some(name) if name == "id" => id = string_literal(&property.value),
            Some(_) => {}
            None => id = None,
        }
    }
    id
}
