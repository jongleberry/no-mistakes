use super::{import_bindings, objects, project_options, Ctx, ImportBinding, Options};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use anyhow::Result;
use oxc_ast::ast::{Expression, FunctionBody};
use oxc_span::GetSpan;
use std::collections::BTreeSet;
use std::path::Path;

pub(super) fn call_project_options(
    callee: &Expression<'_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Option<Vec<Options>>> {
    let Expression::Identifier(identifier) = callee else {
        return Ok(None);
    };
    let name = identifier.name.as_str();
    let (key, result) = if let Some(expression) = ctx.bindings.get(name).copied() {
        let span = expression.span();
        let key = format!("root-call-binding:{}:{}", span.start, span.end);
        if !ctx.local_seen.insert(key.clone()) {
            return Ok(None);
        }
        (
            key,
            ctx.with_binding_scope(name, expression, |scope_ctx| {
                helper_project_options(expression, scope_ctx)
            }),
        )
    } else if let Some(body) = ctx.functions.get(name).copied() {
        let key = format!("root-call-fn:{}:{}", body.span.start, body.span.end);
        if !ctx.local_seen.insert(key.clone()) {
            return Ok(None);
        }
        (
            key,
            ctx.with_module_scope(|module_ctx| body_return_project_options(body, module_ctx)),
        )
    } else if let Some(import) = ctx.imports.get(name).cloned() {
        let key = format!("root-call-import:{name}");
        if !ctx.local_seen.insert(key.clone()) {
            return Ok(None);
        }
        (key, imported_project_options(&import, ctx.path, ctx))
    } else {
        return Ok(None);
    };
    ctx.local_seen.remove(&key);
    result
}

fn imported_project_options(
    import: &ImportBinding,
    base_path: &Path,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Option<Vec<Options>>> {
    crate::integration_tests::test_config::shared_project_arrays::imported_function_options(
        import,
        base_path,
        ctx,
        import_bindings,
        true,
        body_return_project_options,
    )
}

fn helper_project_options(
    expression: &Expression<'_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Option<Vec<Options>>> {
    match unwrap_ts_wrappers(expression) {
        Expression::ArrowFunctionExpression(arrow) => match arrow.body.as_expression() {
            Some(expression) => helper_project_options(expression, ctx),
            None => crate::ast::arrow_function_body(&arrow.body)
                .map(|body| body_return_project_options(body, ctx))
                .unwrap_or(Ok(None)),
        },
        Expression::FunctionExpression(function) => match function.body.as_deref() {
            Some(body) => body_return_project_options(body, ctx),
            None => Ok(None),
        },
        _ => {
            let Some(object) = objects::expression_object(expression, &ctx.bindings) else {
                return Ok(None);
            };
            project_options(object, ctx).map(Some)
        }
    }
}

fn body_return_project_options(
    body: &FunctionBody<'_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Option<Vec<Options>>> {
    super::super::function_returns::returned_projects(body, ctx, helper_project_options)
}

// Follow aliases without executing factories or re-entering a helper scope.
// Only a known Playwright wrapper preserves its single argument.
pub(super) fn bound_object<'a>(
    name: &str,
    ctx: &Ctx<'a, '_>,
) -> Option<&'a oxc_ast::ast::ObjectExpression<'a>> {
    let mut seen = BTreeSet::new();
    let mut value = *ctx.bindings.get(name)?;
    loop {
        value = match unwrap_ts_wrappers(value) {
            Expression::ObjectExpression(object) => return Some(object),
            Expression::Identifier(id) if seen.insert(id.name.as_str()) => {
                *ctx.bindings.get(id.name.as_str())?
            }
            Expression::CallExpression(call)
                if call.arguments.len() == 1 && is_wrapper(&call.callee, ctx) =>
            {
                call.arguments.first()?.as_expression()?
            }
            _ => return None,
        };
    }
}

fn is_wrapper(callee: &Expression<'_>, ctx: &Ctx<'_, '_>) -> bool {
    let (name, expected) = match unwrap_ts_wrappers(callee) {
        Expression::Identifier(id) => (id.name.as_str(), "defineConfig"),
        Expression::StaticMemberExpression(member) if member.property.name == "defineConfig" => {
            let Expression::Identifier(id) = unwrap_ts_wrappers(&member.object) else {
                return false;
            };
            (id.name.as_str(), "*")
        }
        _ => return false,
    };
    !ctx.bindings.contains_key(name)
        && !ctx.functions.contains_key(name)
        && ctx.imports.get(name).is_some_and(|import| {
            import.imported == expected
                && matches!(
                    import.source.as_str(),
                    "@playwright/test" | "playwright/test"
                )
        })
}
