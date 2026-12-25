//! Reads the config a callback returns. A callback can branch on `mode` and can
//! change module values first, so only names it leaves alone count as proven.
use super::{objects, obscure_deadlines, read, shared, Config, Ctx, Scope, Want};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::shared_project_arrays::ModuleScope;
use anyhow::Result;
use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, Expression, FormalParameters, Function,
    FunctionBody, ObjectExpression, Program, Statement,
};
use oxc_span::{GetSpan, Span};
use std::collections::BTreeSet;

mod effects;
mod selecting;

/// Names whose value the caller or the callback body decides at runtime.
#[derive(Clone, Default)]
pub(super) struct Unstable {
    names: BTreeSet<String>,
    /// The ones that can hold a field that selects tests, although their first value
    /// has none: `const base = {}; base.include = ['...']`.
    spreads: BTreeSet<String>,
}

impl Unstable {
    pub(super) fn of_module(program: &Program<'_>, ctx: &Ctx<'_, '_>) -> Self {
        effects::changed_by_module(program, ctx)
    }

    /// The first value of a changed name proves nothing about the later one.
    pub(super) fn forget(&self, ctx: &mut Ctx<'_, '_>) {
        ctx.bindings.retain(|name, _| !self.contains(name));
    }

    pub(super) fn contains(&self, name: &str) -> bool {
        self.names.contains(name)
    }

    /// Whether a field that selects tests reads one of these names.
    pub(super) fn changes(&self, object: &ObjectExpression<'_>, ctx: &Ctx<'_, '_>) -> bool {
        if self.names.is_empty() {
            return false;
        }
        let used = selecting::selecting_names(object, ctx);
        !self.names.is_disjoint(&used.names) || !self.spreads.is_disjoint(&used.spreads)
    }

    fn extend(&mut self, other: Self) {
        self.names.extend(other.names);
        self.spreads.extend(other.spreads);
    }
}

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
    let mut outer = scope.unstable.clone();
    outer.names.retain(|name| !locals.contains_key(name));
    outer.spreads.retain(|name| !locals.contains_key(name));
    unstable.extend(outer);
    bindings.extend(locals);
    let mut scoped = Ctx {
        is_test_object: ctx.is_test_object,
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
        reassigned: ctx.reassigned.clone(),
    };
    if let Some(body) = body {
        unstable.extend(effects::changed_names(body, &scoped));
        unstable.forget(&mut scoped);
    }
    let scope = Scope {
        unstable: &unstable,
        ..scope
    };
    let mut config = read(value, Want::Object, scope, &mut scoped)?;
    obscure_deadlines(&mut config.options, value.span(), &scoped);
    Ok(config)
}
