use super::super::patterns::collect_param_symbols;
use super::{CallbackKind, CallbackParamFinder, FxHashSet, Semantic, Visit};
use crate::test_flow::CallbackParamUse;
use oxc_ast::ast::{ArrowFunctionBody, Expression, FormalParameters, Function, FunctionBody};

pub(in crate::test_flow) fn method_use(
    func: &Function<'_>,
    semantic: &Semantic<'_>,
) -> CallbackParamUse {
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
