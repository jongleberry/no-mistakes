use super::function_returns::unresolved_entry;
use super::{
    array_options, body_return_options, calls, direct_literal_require_binding, exports, members,
    objects, Ctx, ImportBinding, Options,
};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use anyhow::Result;
use oxc_ast::ast::{ArrowFunctionBody, Expression};
use oxc_span::GetSpan;

pub(super) fn expression_options(
    expression: &Expression<'_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Vec<Options>> {
    match unwrap_ts_wrappers(expression) {
        Expression::ArrayExpression(array) => array_options(array, ctx),
        Expression::ObjectExpression(object) => Ok(vec![objects::project_options(object, ctx)?]),
        Expression::Identifier(identifier) => identifier_options(identifier.name.as_str(), ctx),
        Expression::CallExpression(call) => {
            if let Some(import) = direct_literal_require_binding(expression) {
                imported_options(&import, ctx)
            } else if call.arguments.is_empty() {
                if let Expression::Identifier(id) = unwrap_ts_wrappers(&call.callee) {
                    if ctx.is_unresolved_require_binding(id.name.as_str()) {
                        return Ok(vec![unresolved_entry()]);
                    }
                }
                calls::call_options(&call.callee, ctx)
            } else {
                Ok(vec![unresolved_entry()])
            }
        }
        Expression::StaticMemberExpression(member) => {
            let mut options = members::namespace_member_options(member, ctx, &member_ops())?;
            exports::changed::add_changed_member(&mut options, member, ctx)?;
            Ok(options)
        }
        _ => Ok(vec![unresolved_entry()]),
    }
}

fn identifier_options(name: &str, ctx: &mut Ctx<'_, '_>) -> Result<Vec<Options>> {
    if ctx.is_unresolved_require_binding(name) {
        return Ok(vec![unresolved_entry()]);
    }
    if let Some(expression) = ctx.bindings.get(name).copied() {
        if let Some(import) = ctx.module_require_import(name, expression) {
            let key = format!("expr-import:{name}");
            if !ctx.local_seen.insert(key.clone()) {
                return Ok(Vec::new());
            }
            let result = ctx.with_module_scope(|module_ctx| imported_options(&import, module_ctx));
            ctx.local_seen.remove(&key);
            return result;
        }
        let span = expression.span();
        let key = format!("expr-binding:{}:{}:{}", name, span.start, span.end);
        if !ctx.local_seen.insert(key.clone()) {
            return Ok(Vec::new());
        }
        let result = ctx.with_binding_scope(name, expression, |scope_ctx| {
            expression_options(expression, scope_ctx)
        });
        ctx.local_seen.remove(&key);
        return result;
    }
    if let Some(import) = ctx.imports.get(name).cloned() {
        let key = format!("expr-import:{name}");
        if !ctx.local_seen.insert(key.clone()) {
            return Ok(Vec::new());
        }
        let result = imported_options(&import, ctx);
        ctx.local_seen.remove(&key);
        return result;
    }
    Ok(vec![unresolved_entry()])
}

pub(super) fn helper_expression_options(
    expression: &Expression<'_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Vec<Options>> {
    let expression = unwrap_ts_wrappers(expression);
    match expression {
        Expression::ArrowFunctionExpression(arrow) => match &arrow.body {
            ArrowFunctionBody::FunctionBody(body) => body_return_options(body, ctx),
            _ => expression_options(arrow.body.to_expression(), ctx),
        },
        Expression::FunctionExpression(function) => function
            .body
            .as_deref()
            .map(|body| body_return_options(body, ctx))
            .transpose()
            .map(|options| options.unwrap_or_default()),
        _ => expression_options(expression, ctx),
    }
}

pub(in crate::integration_tests::test_config::vitest::project_arrays) fn imported_options(
    import: &ImportBinding,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Vec<Options>> {
    let Some(path) = ctx.resolver.resolve(&import.source, ctx.path) else {
        return Ok(vec![unresolved_entry()]);
    };
    if !ctx.seen.insert(path.clone()) {
        return Ok(Vec::new());
    }
    let result = match crate::integration_tests::runner_config::read_request_source(&path) {
        Err(_) => Ok(vec![unresolved_entry()]),
        Ok(source) => crate::integration_tests::runner_config::with_program(
            &path,
            &source,
            |program, source| {
                let name = &import.imported;
                let mut options = exports::exported_options(program, source, &path, ctx, name)?;
                exports::changed::add_changed_entry(
                    &mut options,
                    (program, source),
                    &path,
                    (name, None),
                    ctx,
                )?;
                Ok(options)
            },
        )
        .and_then(|options| options),
    };
    ctx.seen.remove(&path);
    result
}

pub(super) fn member_ops() -> members::MemberOps<Options> {
    members::MemberOps {
        expression_options,
        imported_options,
        exported_options: exports::exported_options,
        expression_object: objects::expression_object,
        import_bindings: super::import_bindings,
        default_identifier_reexport: true,
        exclude_written_objects: false,
    }
}
