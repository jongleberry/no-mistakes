use super::{
    name, Argument, AstKind, CallExpression, Expression, FunctionBody, GetSpan,
    IdentifierReference, ImportExpression, ModuleMockCall, NewExpression, ObjectExpression,
    ObjectPropertyKind, Semantic, SpreadElement, Statement, TypeScriptModuleFacts,
};

#[path = "mock_boundaries_bindings.rs"]
mod bindings;
#[path = "mock_boundaries_factory.rs"]
mod factory;
#[path = "mock_boundaries_hoisted.rs"]
mod hoisted;

pub(in crate::module_facts) use bindings::mock_binding;

pub(super) fn collect(
    call: &CallExpression<'_>,
    node: oxc_semantic::NodeId,
    semantic: &Semantic<'_>,
    facts: &mut TypeScriptModuleFacts,
) {
    if factory::actual_loader(call) {
        facts.module_mock_actual_spans.push(call.span.into());
    }
    let method = bindings::mock_method(call, semantic);
    super::super::manual::collect(call, semantic, method.is_some(), facts);
    let Some((method, optional)) = method else {
        return;
    };
    let argument = call
        .arguments
        .first()
        .and_then(Argument::as_expression)
        .map(Expression::get_inner_expression);
    let import_kind = if matches!(argument, Some(Expression::ImportExpression(_))) {
        crate::extract::ImportKind::Dynamic
    } else {
        crate::extract::ImportKind::Static
    };
    let specifier = argument.and_then(|expression| match expression {
        Expression::StringLiteral(literal) => Some(crate::ast::js_literal(literal).into_owned()),
        Expression::ImportExpression(import) if import.options.is_none() => {
            match import.source.get_inner_expression() {
                Expression::StringLiteral(literal) => {
                    Some(crate::ast::js_literal(literal).into_owned())
                }
                _ => None,
            }
        }
        _ => None,
    });
    let replacement = call
        .arguments
        .get(1)
        .and_then(Argument::as_expression)
        .map(Expression::get_inner_expression);
    let factory_span = replacement.and_then(|value| match value {
        Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) => {
            Some(value.span().into())
        }
        _ => None,
    });
    let hoisted = method == "mock";
    let full = hoisted
        && top_level(node, semantic)
        && !call.optional
        && !optional
        && specifier.is_some()
        && match call.arguments.len() {
            1 => true,
            2 => replacement.is_some_and(|value| factory::isolated(value, semantic)),
            _ => false,
        };
    facts.module_mock_calls.push(ModuleMockCall {
        // An optional call may use a manual implementation even when it
        // cannot establish the full replacement boundary above.
        automock: matches!(method, "mock" | "doMock") && call.arguments.len() == 1,
        hoisted,
        import_kind,
        specifier,
        factory_span,
        full,
    });
}

fn top_level(node: oxc_semantic::NodeId, semantic: &Semantic<'_>) -> bool {
    let mut ancestors = semantic.nodes().ancestor_kinds(node).filter(|kind| {
        !matches!(
            kind,
            AstKind::ParenthesizedExpression(_)
                | AstKind::TSAsExpression(_)
                | AstKind::TSSatisfiesExpression(_)
                | AstKind::TSNonNullExpression(_)
                | AstKind::TSInstantiationExpression(_)
                | AstKind::TSTypeAssertion(_)
        )
    });
    matches!(ancestors.next(), Some(AstKind::ExpressionStatement(_)))
        && matches!(ancestors.next(), Some(AstKind::Program(_)))
}
