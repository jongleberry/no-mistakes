use super::*;
use oxc_ast::ast::{ArrayExpressionElement, TSType, TSTypeName};

pub(super) fn const_literal<'a, 'b>(expression: &'a Expression<'b>) -> Option<&'a Expression<'b>> {
    let Expression::TSAsExpression(assertion) = expression.without_parentheses() else {
        return None;
    };
    let TSType::TSTypeReference(reference) = &assertion.type_annotation else {
        return None;
    };
    matches!(&reference.type_name, TSTypeName::IdentifierReference(name) if name.name == "const")
        .then(|| assertion.expression.without_parentheses())
}

pub(super) fn runner_dispatch(body: &Statement<'_>, runner: &str) -> Option<(u32, usize)> {
    let statement = match body {
        Statement::BlockStatement(block) => {
            let [statement] = block.body.as_slice() else {
                return None;
            };
            statement
        }
        statement => statement,
    };
    let Statement::ExpressionStatement(statement) = statement else {
        return None;
    };
    let expression = match statement.expression.get_inner_expression() {
        Expression::AwaitExpression(value) => value.argument.get_inner_expression(),
        value => value,
    };
    let Expression::CallExpression(call) = expression else {
        return None;
    };
    if call.optional
        || !matches!(&call.callee, Expression::Identifier(callee) if callee.name != runner)
    {
        return None;
    }
    let mut position = None;
    for (index, argument) in call.arguments.iter().enumerate() {
        let value = argument.as_expression()?.get_inner_expression();
        match value {
            Expression::Identifier(name) if name.name == runner && position.is_none() => {
                position = Some(index);
            }
            Expression::StaticMemberExpression(member)
                if member.property.name == "name"
                    && matches!(&member.object, Expression::Identifier(name) if name.name == runner) =>
                {}
            value if super::super::collect::expression_is_literal(Some(value)) => {}
            _ => return None,
        }
    }
    Some((call.span.start, position?))
}

impl ImportCollector {
    pub(super) fn runner_array(&self, expression: &Expression<'_>) -> Option<Vec<ValueExpression>> {
        let Expression::ArrayExpression(array) = const_literal(expression).unwrap_or(expression)
        else {
            return None;
        };
        if array.elements.is_empty() || array.elements.len() > 32 {
            return None;
        }
        array
            .elements
            .iter()
            .map(|element| match element {
                ArrayExpressionElement::Identifier(_)
                | ArrayExpressionElement::ArrowFunctionExpression(_)
                | ArrayExpressionElement::FunctionExpression(_) => {
                    Some(self.value_expression(element.as_expression()?))
                }
                _ => None,
            })
            .collect()
    }
}
