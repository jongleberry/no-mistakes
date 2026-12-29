use super::{body_written_locals, Context, ImportBinding, ModuleScope};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::shared;
use anyhow::Result;
use oxc_ast::ast::{Expression, FunctionBody, Program, Statement};
use oxc_span::GetSpan;
use std::collections::BTreeMap;
use std::path::Path;

type ExpressionObjectOptions<T> = fn(&Expression<'_>, &mut Context<'_, '_>) -> Result<Option<T>>;

pub(in crate::integration_tests::test_config) struct ObjectCallOps<T> {
    pub expression_object_options: ExpressionObjectOptions<T>,
    pub import_bindings: fn(&Program<'_>) -> BTreeMap<String, ImportBinding>,
    pub mark_uncertain: Option<fn(Option<T>) -> T>,
    pub exclude_written_objects: bool,
}

pub(in crate::integration_tests::test_config) fn call_object_options<T>(
    callee: &Expression<'_>,
    ctx: &mut Context<'_, '_>,
    ops: &ObjectCallOps<T>,
) -> Result<Option<T>> {
    let Expression::Identifier(identifier) = callee else {
        return Ok(None);
    };
    let name = identifier.name.as_str();
    if let Some(expression) = ctx.bindings.get(name).copied() {
        let key = format!(
            "object-call-binding:{}:{}",
            expression.span().start,
            expression.span().end
        );
        if !ctx.local_seen.insert(key.clone()) {
            return Ok(None);
        }
        let result = ctx.with_binding_scope(name, expression, |scope_ctx| {
            helper_object_options(expression, scope_ctx, ops)
        });
        ctx.local_seen.remove(&key);
        return result;
    }
    if let Some(body) = ctx.functions.get(name).copied() {
        let key = format!("object-call-fn:{}:{}", body.span.start, body.span.end);
        if !ctx.local_seen.insert(key.clone()) {
            return Ok(None);
        }
        let result =
            ctx.with_module_scope(|module_ctx| body_return_object_options(body, module_ctx, ops));
        ctx.local_seen.remove(&key);
        return result;
    }
    if let Some(import) = ctx.imports.get(name).cloned() {
        let key = format!("object-call-import:{name}");
        if !ctx.local_seen.insert(key.clone()) {
            return Ok(None);
        }
        let result = imported_object_options(&import, ctx.path, ctx, ops);
        ctx.local_seen.remove(&key);
        return result;
    }
    Ok(None)
}

fn imported_object_options<T>(
    import: &ImportBinding,
    base_path: &Path,
    ctx: &mut Context<'_, '_>,
    ops: &ObjectCallOps<T>,
) -> Result<Option<T>> {
    crate::integration_tests::test_config::shared_project_arrays::imported_function_options(
        import,
        base_path,
        ctx,
        ops.import_bindings,
        ops.exclude_written_objects,
        |body, ctx| body_return_object_options(body, ctx, ops),
    )
}

fn helper_object_options<T>(
    expression: &Expression<'_>,
    ctx: &mut Context<'_, '_>,
    ops: &ObjectCallOps<T>,
) -> Result<Option<T>> {
    match unwrap_ts_wrappers(expression) {
        Expression::ArrowFunctionExpression(arrow) => match arrow.body.as_expression() {
            Some(expression) => (ops.expression_object_options)(expression, ctx),
            None => crate::ast::arrow_function_body(&arrow.body)
                .map(|body| body_return_object_options(body, ctx, ops))
                .unwrap_or(Ok(None)),
        },
        Expression::FunctionExpression(function) => match function.body.as_deref() {
            Some(body) => body_return_object_options(body, ctx, ops),
            None => Ok(None),
        },
        _ => (ops.expression_object_options)(expression, ctx),
    }
}

fn body_return_object_options<T>(
    body: &FunctionBody<'_>,
    ctx: &mut Context<'_, '_>,
    ops: &ObjectCallOps<T>,
) -> Result<Option<T>> {
    let uncertain = ops.mark_uncertain.is_some()
        && super::static_initializer::body_has_uncertain_statements(body, ctx);
    let body_bindings = shared::function_body_bindings(body);
    let declared = shared::declared_body_binding_names(body);
    let result = if !body_bindings.is_empty() || !declared.is_empty() {
        let local_written = body_written_locals(body, &body_bindings);
        let mut bindings = ctx.bindings.clone();
        let mut imports = ctx.imports.clone();
        let mut reassigned = ctx.reassigned.clone();
        for name in &declared {
            bindings.remove(name);
            imports.remove(name);
            reassigned.remove(name);
        }
        bindings.extend(body_bindings);
        reassigned.extend(local_written);
        let mut scoped = Context {
            project_base: ctx.project_base.clone(),
            test_scope: ctx.test_scope,
            source: ctx.source,
            bindings,
            module: Some(ctx.module.unwrap_or(ModuleScope {
                bindings: &ctx.bindings,
                imports: &ctx.imports,
                reassigned: &ctx.reassigned,
            })),
            functions: ctx.functions.clone(),
            imports,
            resolver: ctx.resolver,
            path: ctx.path,
            seen: ctx.seen,
            local_seen: ctx.local_seen,
            object_seen: ctx.object_seen,
            reassigned,
        };
        body_return_object_options_without_locals(body, &mut scoped, ops)?
    } else {
        body_return_object_options_without_locals(body, ctx, ops)?
    };
    if uncertain {
        if let Some(mark) = ops.mark_uncertain {
            return Ok(Some(mark(result)));
        }
    }
    Ok(result)
}

fn body_return_object_options_without_locals<T>(
    body: &FunctionBody<'_>,
    ctx: &mut Context<'_, '_>,
    ops: &ObjectCallOps<T>,
) -> Result<Option<T>> {
    for statement in &body.statements {
        let Statement::ReturnStatement(return_statement) = statement else {
            continue;
        };
        let Some(argument) = &return_statement.argument else {
            continue;
        };
        return (ops.expression_object_options)(argument, ctx);
    }
    Ok(None)
}
