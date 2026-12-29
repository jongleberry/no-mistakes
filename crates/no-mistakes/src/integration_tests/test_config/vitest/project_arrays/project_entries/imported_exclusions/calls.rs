use super::super::super::{shared, Ctx};
use super::{
    extend_expression_exclusions, extend_imported_call_exclusions, GlobalStringProjectExclusions,
};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, FunctionBody, Statement};
use oxc_span::GetSpan;

pub(super) fn extend_call_exclusions(
    callee: &Expression<'_>,
    ctx: &mut Ctx<'_, '_>,
    excluded: &mut GlobalStringProjectExclusions,
) {
    let Expression::Identifier(identifier) = unwrap_ts_wrappers(callee) else {
        return;
    };
    let name = identifier.name.as_str();
    if let Some(expression) = ctx.bindings.get(name).copied() {
        if let Some(import) = ctx.module_require_import(name, expression) {
            let key = format!("excl-call-import:{name}");
            if ctx.local_seen.insert(key.clone()) {
                ctx.with_module_scope(|module_ctx| {
                    extend_imported_call_exclusions(&import, module_ctx, excluded);
                });
                ctx.local_seen.remove(&key);
            }
        } else {
            let key = format!(
                "excl-call-binding:{}:{}",
                expression.span().start,
                expression.span().end
            );
            if ctx.local_seen.insert(key.clone()) {
                ctx.with_binding_scope(name, expression, |scope_ctx| {
                    extend_callable_exclusions(expression, scope_ctx, excluded);
                });
                ctx.local_seen.remove(&key);
            }
        }
    } else if let Some(body) = ctx.functions.get(name).copied() {
        let key = format!("excl-call-fn:{}:{}", body.span.start, body.span.end);
        if ctx.local_seen.insert(key.clone()) {
            ctx.with_module_scope(|module_ctx| {
                extend_function_body_exclusions(body, module_ctx, excluded);
            });
            ctx.local_seen.remove(&key);
        }
    } else if let Some(import) = ctx.imports.get(name).cloned() {
        let key = format!("excl-call-import:{name}");
        if ctx.local_seen.insert(key.clone()) {
            extend_imported_call_exclusions(&import, ctx, excluded);
            ctx.local_seen.remove(&key);
        }
    }
}

pub(super) fn extend_callable_exclusions(
    expression: &Expression<'_>,
    ctx: &mut Ctx<'_, '_>,
    excluded: &mut GlobalStringProjectExclusions,
) {
    match unwrap_ts_wrappers(expression) {
        Expression::ArrowFunctionExpression(arrow) => {
            if let Some(expression) = arrow.body.as_expression() {
                extend_expression_exclusions(expression, ctx, excluded);
            } else if let Some(body) = crate::ast::arrow_function_body(&arrow.body) {
                extend_function_body_exclusions(body, ctx, excluded);
            }
        }
        Expression::FunctionExpression(function) => {
            if let Some(body) = &function.body {
                extend_function_body_exclusions(body, ctx, excluded);
            }
        }
        _ => {}
    }
}

pub(super) fn extend_function_body_exclusions(
    body: &FunctionBody<'_>,
    ctx: &mut Ctx<'_, '_>,
    excluded: &mut GlobalStringProjectExclusions,
) {
    let body_bindings = shared::function_body_bindings(body);
    if body_bindings.is_empty() {
        return extend_return_exclusions(body, ctx, excluded);
    }
    let mut bindings = ctx.bindings.clone();
    bindings.extend(body_bindings);
    let mut scoped = Ctx {
        project_base: ctx.project_base.clone(),
        test_scope: ctx.test_scope,
        source: ctx.source,
        bindings,
        module: Some(ctx.module.unwrap_or(
            crate::integration_tests::test_config::shared_project_arrays::ModuleScope {
                bindings: &ctx.bindings,
                imports: &ctx.imports,
                reassigned: &ctx.reassigned,
            },
        )),
        functions: ctx.functions.clone(),
        imports: ctx.imports.clone(),
        resolver: ctx.resolver,
        path: ctx.path,
        seen: ctx.seen,
        local_seen: ctx.local_seen,
        object_seen: ctx.object_seen,
        reassigned: ctx.reassigned.clone(),
    };
    extend_return_exclusions(body, &mut scoped, excluded);
}

fn extend_return_exclusions(
    body: &FunctionBody<'_>,
    ctx: &mut Ctx<'_, '_>,
    excluded: &mut GlobalStringProjectExclusions,
) {
    let Some(argument) = body
        .statements
        .iter()
        .find_map(|statement| match statement {
            Statement::ReturnStatement(return_statement) => return_statement.argument.as_ref(),
            _ => None,
        })
    else {
        return;
    };
    extend_expression_exclusions(argument, ctx, excluded);
}
