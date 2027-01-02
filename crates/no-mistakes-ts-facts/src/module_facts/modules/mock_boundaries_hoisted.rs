use super::super::mocks::hoisted::{
    destructured_key, has_init_property, top_level_const_declarator,
};
use super::bindings::mock_binding;
use super::{Argument, Expression, ObjectExpression, ObjectPropertyKind, Semantic, Statement};

pub(super) fn proven(expression: &Expression<'_>, semantic: &Semantic<'_>) -> bool {
    let Expression::Identifier(identifier) = expression.get_inner_expression() else {
        return false;
    };
    let Some((symbol, declarator)) = top_level_const_declarator(identifier, semantic) else {
        return false;
    };
    let Some(object) = declarator
        .init
        .as_ref()
        .and_then(|init| hoisted_object(init, semantic))
    else {
        return false;
    };
    match &declarator.id {
        oxc_ast::ast::BindingPattern::BindingIdentifier(_) => true,
        oxc_ast::ast::BindingPattern::ObjectPattern(pattern) if pattern.rest.is_none() => {
            destructured_key(pattern.as_ref(), symbol)
                .is_some_and(|key| has_init_property(object, key))
        }
        _ => false,
    }
}

fn hoisted_object<'a>(
    init: &'a Expression<'a>,
    semantic: &Semantic<'a>,
) -> Option<&'a ObjectExpression<'a>> {
    let Expression::CallExpression(call) = init.get_inner_expression() else {
        return None;
    };
    let member = call.callee.get_inner_expression().as_member_expression()?;
    let Expression::Identifier(object) = member.object().get_inner_expression() else {
        return None;
    };
    if call.optional
        || member.optional()
        || member.static_property_name().and_then(|name| name.as_str()) != Some("hoisted")
        || !mock_binding(object, semantic)
        || call.arguments.len() != 1
    {
        return None;
    }
    let Some(Argument::ArrowFunctionExpression(function)) = call.arguments.first() else {
        return None;
    };
    let body = function.body.as_expression().or_else(|| {
        match function.body.as_function_body()?.statements.as_slice() {
            [Statement::ReturnStatement(statement)] => statement.argument.as_ref(),
            _ => None,
        }
    });
    if !function.params.items.is_empty() || function.params.rest.is_some() || function.r#async {
        return None;
    }
    let Some(Expression::ObjectExpression(object)) = body.map(Expression::get_inner_expression)
    else {
        return None;
    };
    inert_object(object, semantic).then_some(object)
}

fn inert_object(object: &ObjectExpression<'_>, semantic: &Semantic<'_>) -> bool {
    object.properties.iter().all(|property| {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            return false;
        };
        !property.key.is_computed()
            && crate::ast::property_key_name(&property.key).is_some_and(|key| key != "__proto__")
            && inert_value(&property.value, semantic)
    })
}

fn inert_value(value: &Expression<'_>, semantic: &Semantic<'_>) -> bool {
    match value.get_inner_expression() {
        Expression::ObjectExpression(object) => inert_object(object, semantic),
        Expression::TemplateLiteral(template) => template.expressions.is_empty(),
        Expression::CallExpression(call) => {
            let Some(member) = call.callee.get_inner_expression().as_member_expression() else {
                return false;
            };
            matches!(member.object().get_inner_expression(), Expression::Identifier(object) if mock_binding(object, semantic))
                && member.static_property_name().and_then(|name| name.as_str()) == Some("fn")
                && !call.optional
                && !member.optional()
                && call.arguments.iter().all(|argument| {
                    argument
                        .as_expression()
                        .is_some_and(|argument| inert_value(argument, semantic))
                })
        }
        other => other.is_literal(),
    }
}

#[cfg(test)]
#[path = "mock_boundaries_hoisted_tests.rs"]
mod tests;
