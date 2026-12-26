use super::{declarations, BTreeMap, BTreeSet, Expression, Program};
use oxc_ast::ast::{
    ArrowFunctionBody, CallExpression, FormalParameters, FunctionBody, ObjectPropertyKind,
    Statement,
};

/// A local factory may accept a mode or options instead of a Next config.
/// Prefer its return unless it forwards an input through a wrapper.
pub(super) fn factory<'a>(
    program: &'a Program<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    call: &'a CallExpression<'a>,
) -> bool {
    let mut callee = call.callee.get_inner_expression();
    let mut seen = BTreeSet::new();
    while let Expression::Identifier(id) = callee {
        if !seen.insert(id.name.as_str()) {
            return false;
        }
        if let Some(value) = bindings.get(id.name.as_str()) {
            callee = value.get_inner_expression();
        } else {
            return declarations::find(program, Some(id.name.as_str()))
                .is_some_and(|function| factory_body(function.body.as_deref(), &function.params));
        }
    }
    match callee {
        Expression::ArrowFunctionExpression(arrow) => match &arrow.body {
            ArrowFunctionBody::FunctionBody(body) => factory_body(Some(body), &arrow.params),
            body => body
                .as_expression()
                .is_some_and(|value| factory_value(value, &arrow.params)),
        },
        Expression::FunctionExpression(function) => {
            factory_body(function.body.as_deref(), &function.params)
        }
        _ => false,
    }
}

fn factory_body(body: Option<&FunctionBody<'_>>, params: &FormalParameters<'_>) -> bool {
    let Some(body) = body else { return false };
    match body.statements.as_slice() {
        [Statement::ReturnStatement(ret)] => ret
            .argument
            .as_ref()
            .is_some_and(|value| factory_value(value, params)),
        _ => true,
    }
}

fn factory_value(value: &Expression<'_>, params: &FormalParameters<'_>) -> bool {
    let forwards = |expression: &Expression<'_>| {
        let Expression::Identifier(id) = expression.get_inner_expression() else {
            return false;
        };
        params
            .items
            .first()
            .and_then(|param| super::super::binding_identifier_name(&param.pattern))
            == Some(id.name.as_str())
    };
    if let Expression::ObjectExpression(object) = value.get_inner_expression() {
        let mut wrapped = false;
        for property in &object.properties {
            match property {
                ObjectPropertyKind::SpreadProperty(spread) => wrapped |= forwards(&spread.argument),
                ObjectPropertyKind::ObjectProperty(p)
                    if p.key.is_specific_static_name("basePath") =>
                {
                    return true
                }
                _ => {}
            }
        }
        return !wrapped;
    }
    !forwards(value)
}
