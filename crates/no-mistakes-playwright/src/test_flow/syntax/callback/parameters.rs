use super::super::patterns::collect_param_symbols;
use super::{CallbackKind, CallbackParamFinder, FxHashSet, Semantic, Visit};
use crate::test_flow::CallbackParamUse;
use oxc_ast::ast::{ArrowFunctionBody, Expression, FormalParameters, Function, FunctionBody};

pub(in crate::test_flow) fn method_use(
    func: &Function<'_>,
    semantic: &Semantic<'_>,
) -> CallbackParamUse {
    if func.generator && unused_iterator(func, semantic) {
        return CallbackParamUse::default();
    }
    inspect(
        func.r#async,
        &func.params,
        None,
        func.body.as_deref(),
        semantic,
    )
}

pub(in crate::test_flow) fn param_use(
    expr: &Expression<'_>,
    semantic: &Semantic<'_>,
) -> CallbackParamUse {
    match expr.get_inner_expression() {
        Expression::ArrowFunctionExpression(arrow) => inspect(
            arrow.r#async,
            &arrow.params,
            Some(&arrow.body),
            None,
            semantic,
        ),
        Expression::FunctionExpression(func) => method_use(func, semantic),
        _ => CallbackParamUse::default(),
    }
}

fn inspect<'ast>(
    is_async: bool,
    params: &FormalParameters<'ast>,
    arrow_body: Option<&ArrowFunctionBody<'ast>>,
    fn_body: Option<&FunctionBody<'ast>>,
    semantic: &Semantic<'_>,
) -> CallbackParamUse {
    let symbols = collect_param_symbols(params, semantic);
    if symbols.is_empty() {
        return CallbackParamUse {
            is_async,
            ..CallbackParamUse::default()
        };
    }
    let mut finder = CallbackParamFinder {
        semantic,
        tracked: symbols.into_iter().collect(),
        value_params: super::methods::value_parameters(params, semantic),
        constructed: FxHashSet::default(),
        event_param: match params.items.as_slice() {
            [param] if param.initializer.is_none() && params.rest.is_none() => {
                match &param.pattern {
                    oxc_ast::ast::BindingPattern::BindingIdentifier(id) => id
                        .symbol_id
                        .get()
                        .filter(|&id| super::events::stable_receiver(semantic, id)),
                    _ => None,
                }
            }
            _ => None,
        },
        route_requests: FxHashSet::default(),
        is_async,
        await_depth: 0,
        mapper_depth: 0,
        found_unawaited: false,
        kind: CallbackKind::Safe,
    };
    let block = match arrow_body {
        Some(ArrowFunctionBody::FunctionBody(body)) => Some(body.as_ref()),
        _ => fn_body,
    };
    if let Some(body) = block {
        finder.visit_function_body(body);
    } else if let Some(expr) = arrow_body.and_then(ArrowFunctionBody::as_expression) {
        finder.visit_expression(expr);
    }
    CallbackParamUse {
        unawaited: finder.found_unawaited,
        kind: finder.kind,
        is_async,
    }
}

// Collection callbacks can return generators without advancing them. Keep
// checking possible consumers when the result escapes or parameters run code.
fn unused_iterator(func: &Function<'_>, semantic: &Semantic<'_>) -> bool {
    use oxc_ast::{ast::BindingPattern, AstKind};
    if func.params.rest.is_some()
        || func.params.items.iter().any(|param| {
            param.initializer.is_some()
                || !matches!(param.pattern, BindingPattern::BindingIdentifier(_))
        })
    {
        return false;
    }
    let nodes = semantic.nodes();
    let AstKind::CallExpression(call) = nodes.parent_kind(func.node_id()) else {
        return false;
    };
    let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
        return false;
    };
    if !crate::test_flow::containers::is_collection_method(member.property.name.as_str()) {
        return false;
    }
    match nodes.parent_kind(call.node_id()) {
        AstKind::ExpressionStatement(_) => true,
        AstKind::VariableDeclarator(decl) => {
            matches!(&decl.id, BindingPattern::BindingIdentifier(id)
            if id.symbol_id.get().is_some_and(|symbol| semantic.symbol_references(symbol).next().is_none()))
        }
        _ => false,
    }
}
