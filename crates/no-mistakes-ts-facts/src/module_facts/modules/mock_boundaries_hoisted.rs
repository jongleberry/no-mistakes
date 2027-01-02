use super::bindings::mock_binding;
use super::{
    Argument, AstKind, Expression, ObjectExpression, ObjectPropertyKind, Semantic, Statement,
};

pub(super) fn proven(expression: &Expression<'_>, semantic: &Semantic<'_>) -> bool {
    let Expression::Identifier(identifier) = expression.get_inner_expression() else {
        return false;
    };
    let Some(symbol) = identifier
        .reference_id
        .get()
        .and_then(|reference| semantic.scoping().get_reference(reference).symbol_id())
    else {
        return false;
    };
    if !semantic.scoping().symbol_flags(symbol).is_const_variable()
        || semantic
            .scoping()
            .get_resolved_references(symbol)
            .any(|reference| reference.is_write())
    {
        return false;
    }
    let declaration = semantic.scoping().symbol_declaration(symbol);
    let AstKind::VariableDeclarator(declarator) = semantic.nodes().kind(declaration) else {
        return false;
    };
    let top_level = matches!(
        semantic.nodes().parent_kind(declaration),
        AstKind::VariableDeclaration(_)
    ) && matches!(
        semantic
            .nodes()
            .parent_kind(semantic.nodes().parent_id(declaration)),
        AstKind::Program(_)
    );
    let Some(object) = declarator
        .init
        .as_ref()
        .and_then(|init| hoisted_object(init, semantic))
    else {
        return false;
    };
    if !top_level {
        return false;
    }
    match &declarator.id {
        oxc_ast::ast::BindingPattern::BindingIdentifier(_) => true,
        oxc_ast::ast::BindingPattern::ObjectPattern(pattern) if pattern.rest.is_none() => {
            destructured_key(pattern, symbol).is_some_and(|key| has_init_property(object, key))
        }
        _ => false,
    }
}

fn destructured_key<'a>(
    pattern: &'a oxc_ast::ast::ObjectPattern<'a>,
    symbol: oxc_semantic::SymbolId,
) -> Option<&'a str> {
    let prop = pattern.properties.iter().find(|prop| {
        matches!(
            &prop.value,
            oxc_ast::ast::BindingPattern::BindingIdentifier(binding) if binding.symbol_id() == symbol
        )
    })?;
    if prop.key.is_computed() {
        return None;
    }
    match &prop.key {
        oxc_ast::ast::PropertyKey::StaticIdentifier(id) if id.name != "__proto__" => {
            Some(id.name.as_str())
        }
        oxc_ast::ast::PropertyKey::StringLiteral(lit) if lit.value != "__proto__" => {
            lit.value.as_str()
        }
        _ => None,
    }
}

fn has_init_property(object: &ObjectExpression<'_>, key: &str) -> bool {
    object.properties.iter().any(|property| {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            return false;
        };
        !property.key.is_computed()
            && crate::ast::property_key_name(&property.key).as_deref() == Some(key)
    })
}

fn hoisted_object<'a>(
    init: &'a Expression<'a>,
    semantic: &Semantic<'a>,
) -> Option<&'a ObjectExpression<'a>> {
    let Expression::CallExpression(call) = init.get_inner_expression() else {
        return None;
    };
    let Some(member) = call.callee.get_inner_expression().as_member_expression() else {
        return None;
    };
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
