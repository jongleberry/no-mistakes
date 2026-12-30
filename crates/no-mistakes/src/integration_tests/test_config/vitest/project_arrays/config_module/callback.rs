//! Reads the config a callback returns. A callback can branch on `mode` and can
//! change module values first, so only names it leaves alone count as proven.
use super::{objects, obscure_deadlines, read, shared, Config, Ctx, Scope, Want};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::shared_project_arrays::ModuleScope;
use anyhow::Result;
use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, Expression, FormalParameters, Function,
    FunctionBody, Statement,
};
use oxc_span::{GetSpan, Span};

mod effects;
mod forwarded;
mod includes;
mod setups;
pub(super) use forwarded::argument;
pub(in super::super) use includes::{extend_literals, for_each_addition};
mod selecting;
mod unstable;
pub(in super::super) use unstable::changed_names;
pub(super) use unstable::Unstable;

/// Whether this is `() => ({ ... })`, or a function with only such a `return`.
pub(super) fn returns_literal(callback: &Expression<'_>) -> bool {
    let is_literal = |value: &Expression<'_>| {
        matches!(unwrap_ts_wrappers(value), Expression::ObjectExpression(_))
    };
    let returns = |body: &FunctionBody<'_>| {
        matches!(body.statements.as_slice(), [Statement::ReturnStatement(statement)]
            if statement.argument.as_ref().is_some_and(is_literal))
    };
    match unwrap_ts_wrappers(callback) {
        Expression::ArrowFunctionExpression(arrow) => {
            !arrow.params.has_parameter()
                && match &arrow.body {
                    ArrowFunctionBody::FunctionBody(body) => returns(body),
                    body => is_literal(body.to_expression()),
                }
        }
        Expression::FunctionExpression(function) => {
            !function.params.has_parameter() && function.body.as_deref().is_some_and(returns)
        }
        _ => false,
    }
}

pub(super) fn read_arrow(
    arrow: &ArrowFunctionExpression<'_>,
    scope: Scope<'_, '_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Config> {
    match &arrow.body {
        ArrowFunctionBody::FunctionBody(body) => {
            read_body(&arrow.params, body, arrow.span, scope, ctx)
        }
        body => {
            let value = body.to_expression();
            read_return(&arrow.params, None, value, scope, ctx)
        }
    }
}

pub(super) fn read_function(
    function: &Function<'_>,
    scope: Scope<'_, '_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Config> {
    match &function.body {
        Some(body) if !function.generator => {
            read_body(&function.params, body, function.span, scope, ctx)
        }
        _ => Ok(Config::unread(function.span)),
    }
}

fn read_body(
    params: &FormalParameters<'_>,
    body: &FunctionBody<'_>,
    span: Span,
    scope: Scope<'_, '_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Config> {
    let returned = body
        .statements
        .iter()
        .find_map(|statement| match statement {
            Statement::ReturnStatement(statement) => statement.argument.as_ref(),
            _ => None,
        });
    match returned {
        // Another `return` can give a different config.
        Some(value) if effects::return_count(body) == 1 => {
            read_return(params, Some(body), value, scope, ctx)
        }
        _ => Ok(Config::unread(span)),
    }
}

fn read_return(
    params: &FormalParameters<'_>,
    body: Option<&FunctionBody<'_>>,
    value: &Expression<'_>,
    scope: Scope<'_, '_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Config> {
    let mut unstable = Unstable::default();
    unstable.names.insert("arguments".to_owned());
    let patterns = params.items.iter().map(|item| &item.pattern);
    let rest = params.rest.iter().map(|rest| &rest.rest.argument);
    for pattern in patterns.chain(rest) {
        for identifier in pattern.get_binding_identifiers() {
            unstable.names.insert(identifier.name.to_string());
        }
    }
    let mut bindings = ctx.bindings.clone();
    let mut imports = ctx.imports.clone();
    let mut functions = ctx.functions.clone();
    let locals = body.map(shared::function_body_bindings).unwrap_or_default();
    let declared = body.map(shared::declared_body_binding_names);
    // A destructured or unset local has no value to read.
    let unset = declared.into_iter().flatten();
    unstable
        .names
        .extend(unset.filter(|name| !locals.contains_key(name)));
    for name in unstable.names.iter().chain(locals.keys()) {
        bindings.remove(name);
        imports.remove(name);
        functions.remove(name);
    }
    unstable.extend(scope.unstable.without(&locals));
    let mut reassigned = ctx.reassigned.clone();
    // A local is another list than the one of the module that changes.
    reassigned.retain(|name| !(scope.unstable.contains(name) && locals.contains_key(name)));
    bindings.extend(locals);
    let mut scoped = Ctx {
        project_base: ctx.project_base.clone(),
        test_scope: ctx.test_scope,
        source: ctx.source,
        bindings,
        module: Some(ctx.module.unwrap_or(ModuleScope {
            bindings: &ctx.bindings,
            imports: &ctx.imports,
            reassigned: &ctx.reassigned,
        })),
        functions,
        imports,
        resolver: ctx.resolver,
        path: ctx.path,
        seen: ctx.seen,
        local_seen: ctx.local_seen,
        object_seen: ctx.object_seen,
        reassigned,
    };
    unstable.forget(&mut scoped);
    let argument = scope.argument;
    let scope = Scope {
        argument: None,
        unstable: &unstable,
        ..scope
    };
    let mut config = read(value, Want::Object, scope, &mut scoped)?;
    if let Some(input) = argument.filter(|_| body.is_none_or(|body| body.statements.len() == 1)) {
        forwarded::resolve(input, params, value, &scoped, &mut config.options);
    }
    if let Some(body) = body.filter(|body| {
        use objects::spread_keys::{ROOT_KEYS, TEST_KEYS};
        shared::callback::changed(
            body,
            value,
            &scoped.bindings,
            &scoped.functions,
            |key| ROOT_KEYS.contains(&key) || TEST_KEYS.contains(&key),
            |callee| {
                let Expression::Identifier(id) = unwrap_ts_wrappers(callee) else {
                    return false;
                };
                scoped.imports.get(id.name.as_str()).is_some_and(|import| {
                    matches!(import.source.as_str(), "vitest/config" | "vite")
                        && matches!(
                            import.imported.as_str(),
                            "mergeConfig" | "defineConfig" | "defineProject"
                        )
                })
            },
            |name| effects::is_constant(name, &scoped),
        )
    }) {
        // Keep literal candidates, but no root or exclude can narrow this plan.
        setups::retain_unread(&mut config, value, &scoped);
        config.mark_partial(value.span().start);
        config.options.root = None;
        config.options.unread_exclude = true;
        config.options.exclude = None;
        includes::retain_literals(body, &scoped.bindings, &mut config.options, scoped.source);
    }
    obscure_deadlines(&mut config.options, value.span(), &scoped);
    Ok(config)
}
