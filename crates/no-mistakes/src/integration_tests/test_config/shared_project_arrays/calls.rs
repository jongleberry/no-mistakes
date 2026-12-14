use super::{Context, ImportBinding};
use anyhow::Result;
use oxc_ast::ast::{Expression, FunctionBody};
use oxc_span::GetSpan;

type ExpressionOptions<T> = fn(&Expression<'_>, &mut Context<'_, '_>) -> Result<Vec<T>>;
type BodyOptions<T> = fn(&FunctionBody<'_>, &mut Context<'_, '_>) -> Result<Vec<T>>;
type ImportedOptions<T> = fn(&ImportBinding, &mut Context<'_, '_>) -> Result<Vec<T>>;

pub(in crate::integration_tests::test_config) fn call_options<T>(
    callee: &Expression<'_>,
    ctx: &mut Context<'_, '_>,
    expression_options: ExpressionOptions<T>,
    body_options: BodyOptions<T>,
    imported_options: ImportedOptions<T>,
) -> Result<Vec<T>> {
    match callee {
        Expression::Identifier(identifier) => call_identifier_options(
            identifier.name.as_str(),
            ctx,
            expression_options,
            body_options,
            imported_options,
        ),
        Expression::StaticMemberExpression(member) => {
            let Expression::Identifier(object) = &member.object else {
                return Ok(Vec::new());
            };
            let Some(import) = ctx.imports.get(object.name.as_str()).cloned() else {
                return Ok(Vec::new());
            };
            if import.imported != "*" {
                return Ok(Vec::new());
            }
            imported_options(
                &ImportBinding {
                    source: import.source,
                    imported: member.property.name.to_string(),
                },
                ctx,
            )
        }
        _ => Ok(Vec::new()),
    }
}

fn call_identifier_options<T>(
    name: &str,
    ctx: &mut Context<'_, '_>,
    expression_options: ExpressionOptions<T>,
    body_options: BodyOptions<T>,
    imported_options: ImportedOptions<T>,
) -> Result<Vec<T>> {
    if let Some(expression) = ctx.bindings.get(name).copied() {
        if let Some(import) = ctx.module_require_import(name, expression) {
            let key = format!("call-import:{name}");
            if !ctx.local_seen.insert(key.clone()) {
                return Ok(Vec::new());
            }
            let result = ctx.with_module_scope(|module_ctx| imported_options(&import, module_ctx));
            ctx.local_seen.remove(&key);
            return result;
        }
        let span = expression.span();
        let key = format!("call-binding:{}:{}", span.start, span.end);
        if !ctx.local_seen.insert(key.clone()) {
            return Ok(Vec::new());
        }
        let result = ctx.with_binding_scope(name, expression, |scope_ctx| {
            expression_options(expression, scope_ctx)
        });
        ctx.local_seen.remove(&key);
        return result;
    }
    if let Some(body) = ctx.functions.get(name).copied() {
        let key = format!("call-fn:{}:{}", body.span.start, body.span.end);
        if !ctx.local_seen.insert(key.clone()) {
            return Ok(Vec::new());
        }
        let result = ctx.with_module_scope(|module_ctx| body_options(body, module_ctx));
        ctx.local_seen.remove(&key);
        return result;
    }
    if let Some(import) = ctx.imports.get(name).cloned() {
        let key = format!("call-import:{name}");
        if ctx.local_seen.insert(key.clone()) {
            let result = imported_options(&import, ctx);
            ctx.local_seen.remove(&key);
            return result;
        }
    }
    Ok(Vec::new())
}
