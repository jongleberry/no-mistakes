use oxc_ast::{
    ast::{BindingPattern, CallExpression, Expression, TSType, TSTypeAnnotation},
    AstKind,
};
use oxc_semantic::Semantic;

// A wrapper around a synchronous formatter passes its parameter to a call too.
// Only trust a single stable declaration, never the helper's spelling.
pub(super) fn is_formatter(call: &CallExpression<'_>, semantic: &Semantic<'_>) -> bool {
    let Expression::Identifier(id) = call.callee.get_inner_expression() else {
        return false;
    };
    let scope = semantic.scoping();
    let Some(symbol) = id
        .reference_id
        .get()
        .and_then(|id| scope.get_reference(id).symbol_id())
    else {
        return false;
    };
    if scope.symbol_is_mutated(symbol) || !scope.symbol_redeclarations(symbol).is_empty() {
        return false;
    }
    match semantic.symbol_declaration(symbol).kind() {
        AstKind::Function(function) if function.declare => {
            matches!(function.params.items.as_slice(), [param] if primitive(param.type_annotation.as_deref()))
                && function.params.rest.is_none()
                && primitive(function.return_type.as_deref())
        }
        AstKind::VariableDeclarator(decl) => matches!(
            decl.init.as_ref().map(Expression::get_inner_expression),
            Some(Expression::ArrowFunctionExpression(arrow)) if pure_formatter(arrow)
        ),
        _ => false,
    }
}

pub(super) fn primitive(annotation: Option<&TSTypeAnnotation<'_>>) -> bool {
    matches!(
        annotation.map(|a| &a.type_annotation),
        Some(TSType::TSStringKeyword(_) | TSType::TSNumberKeyword(_) | TSType::TSBooleanKeyword(_))
    )
}

fn pure_formatter(arrow: &oxc_ast::ast::ArrowFunctionExpression<'_>) -> bool {
    let [param] = arrow.params.items.as_slice() else {
        return false;
    };
    let BindingPattern::BindingIdentifier(id) = &param.pattern else {
        return false;
    };
    if arrow.r#async
        || arrow.params.rest.is_some()
        || param.initializer.is_some()
        || !primitive(param.type_annotation.as_deref())
    {
        return false;
    }
    let Some(mut value) = arrow.body.as_expression() else {
        return false;
    };
    // Follow only zero-argument value reads rooted in the parameter.
    while let Expression::CallExpression(call) = value.get_inner_expression() {
        let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
            return false;
        };
        if !call.arguments.is_empty()
            || !super::methods::is_sync_value_method(member.property.name.as_str())
        {
            return false;
        }
        value = &member.object;
    }
    matches!(value.get_inner_expression(), Expression::Identifier(receiver) if receiver.name == id.name)
}
