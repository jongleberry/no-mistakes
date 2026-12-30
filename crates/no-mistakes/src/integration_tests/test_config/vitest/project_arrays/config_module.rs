//! Reads the config a module exports: a plain object, `defineConfig`,
//! `mergeConfig`, a callback, or an import of one of these.
use super::root_spreads::ProjectList;
use super::{objects, shared, Ctx, Options};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::vitest::is_vitest_project_array_path;
use anyhow::Result;
use oxc_ast::ast::{CallExpression, Expression, Program};
use oxc_span::{GetSpan, Span};
mod callback;
mod calls;
mod entry;
mod exports;
mod imports;
mod parts;
mod possible;
mod settle;
use callback::Unstable;
pub(super) use callback::{changed_names, extend_literals, for_each_addition};
pub(super) use entry::project_entry;
use objects::spread_keys::selects_tests;
pub(super) use parts::Config;
use parts::{obscure_deadlines, read_object};
pub(super) use possible::keep_unread_entries;
pub(in crate::integration_tests::test_config::vitest) use possible::unread_config;
pub(super) use settle::settle_workspace;

/// What the runner accepts at one place in the config.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Want {
    /// `mergeConfig` takes objects only.
    Object,
    /// An exported config is an object or a callback returning one.
    ObjectOrCallback,
    /// The callee of `viteConfig(env)`.
    Callback,
}

#[derive(Clone, Copy)]
struct Scope<'a, 's> {
    program: Option<&'a Program<'a>>,
    /// Names the module or a callback can change before the runner reads them.
    unstable: &'s Unstable,
    projects: parts::Expansion,
    argument: Option<&'s oxc_ast::ast::ObjectExpression<'s>>,
    /// The config has a form that is only read when every value is certain: an
    /// unreadable or replaceable field makes it unread instead of failing the run.
    lenient: bool,
}

/// `None` means that the module has no default export, so it is no runner config.
pub(super) fn exported_config(
    program: &Program<'_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Option<Config>> {
    let object = shared::default_export_object(program, &ctx.bindings);
    let scope = Scope {
        projects: parts::Expansion::Local,
        program: Some(program),
        unstable: &Unstable::default(),
        argument: None,
        lenient: object.is_none(),
    };
    let config = imports::exported(program, "default", Want::ObjectOrCallback, scope, ctx)?;
    match (config, object) {
        // A workspace file has its own reader for the list that it exports.
        (Some(unread), Some(object)) if !unread.read && !is_vitest_project_array_path(ctx.path) => {
            possible::from_preset(unread, object, scope, ctx).map(Some)
        }
        // A config whose object is behind a merge, an import or a callback.
        (Some(mut config), None) => {
            config.options.proven_only = !config.plain_callback;
            Ok(Some(config))
        }
        (config, _) => Ok(config),
    }
}

fn read(
    expression: &Expression<'_>,
    want: Want,
    scope: Scope<'_, '_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Config> {
    let span = expression.span();
    match unwrap_ts_wrappers(expression) {
        Expression::ObjectExpression(object) if want != Want::Callback => {
            read_object(object, scope, ctx)
        }
        Expression::ArrowFunctionExpression(arrow) if want != Want::Object => {
            callback::read_arrow(arrow, scope, ctx)
        }
        Expression::FunctionExpression(function) if want != Want::Object => {
            callback::read_function(function, scope, ctx)
        }
        Expression::Identifier(identifier) => {
            read_name(identifier.name.as_str(), span, want, scope, ctx)
        }
        Expression::StaticMemberExpression(member) => {
            match calls::namespace_import(member, &ctx.imports) {
                Some(import) => imports::imported(&import, span, want, scope, ctx),
                None => Ok(Config::unread(span)),
            }
        }
        Expression::CallExpression(call) if !call.optional => {
            read_call(call, expression, want, scope, ctx)
        }
        _ => Ok(Config::unread(span)),
    }
}

fn read_name(
    name: &str,
    span: Span,
    want: Want,
    scope: Scope<'_, '_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Config> {
    let changed = scope.unstable.contains(name);
    let mut config = if let Some(bound) = ctx.bindings.get(name).copied() {
        if let Some(import) = ctx.module_require_import(name, bound) {
            ctx.with_module_scope(|ctx| imports::imported(&import, span, want, scope, ctx))?
        } else {
            let key = format!("config:{}:{}", bound.span().start, bound.span().end);
            if !ctx.local_seen.insert(key.clone()) {
                return Ok(Config::unread(span));
            }
            let config = ctx.with_binding_scope(name, bound, |ctx| read(bound, want, scope, ctx));
            ctx.local_seen.remove(&key);
            config?
        }
    } else if let Some(import) = ctx.imports.get(name).cloned() {
        imports::imported(&import, span, want, scope, ctx)?
    } else if let Some(function) = scope
        .program
        .filter(|_| want != Want::Object && ctx.functions.contains_key(name))
        .and_then(|program| exports::declared_function(program, name))
    {
        callback::read_function(function, scope, ctx)?
    } else {
        Config::unread(span)
    };
    objects::unprove_deadlines(&mut config.options, ctx, span);
    if changed && config.read {
        config.mark_incomplete(span.start);
    }
    Ok(config)
}

fn read_call(
    call: &CallExpression<'_>,
    expression: &Expression<'_>,
    want: Want,
    scope: Scope<'_, '_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Config> {
    let role = calls::role(&call.callee, scope.program, ctx);
    if let (Some((calls::Role::Define, direct)), [argument]) = (role, call.arguments.as_slice()) {
        if let Some(argument) = argument.as_expression() {
            let mut config = read(argument, want, scope, ctx)?;
            config.plain_callback = callback::returns_literal(argument);
            if !direct {
                obscure_deadlines(&mut config.options, expression.span(), ctx);
            }
            return Ok(config);
        }
    }
    if let (Some((calls::Role::Merge, direct)), true) = (role, want != Want::Callback) {
        return Ok(parts::read_merge(call, direct, scope, ctx)?.marked_as_called());
    }
    // An unknown wrapper such as `getViteConfig({ test })` keeps its first object
    // argument. An object without config fields is only an input of the function.
    if want != Want::Callback {
        let object = objects::expression_object(expression, &ctx.bindings);
        if let Some(object) = object.filter(|object| selects_tests(object, &ctx.bindings)) {
            let mut config = read_object(object, scope, ctx)?;
            obscure_deadlines(&mut config.options, expression.span(), ctx);
            // The call can add a base, which a part of a config must not hide.
            let adds = want == Want::Object || calls::runs_repository_code(&call.callee, ctx);
            if adds && config.read {
                config.mark_partial(expression.span().start);
            }
            return Ok(config);
        }
    }
    let scope = Scope {
        argument: callback::argument(call),
        lenient: true,
        ..scope
    };
    let config = match unwrap_ts_wrappers(&call.callee) {
        // `viteConfig(env)` runs a callback config from this or another module.
        Expression::Identifier(callee) => {
            let name = callee.name.as_str();
            read_name(name, expression.span(), Want::Callback, scope, ctx)?
        }
        _ => Config::unread(expression.span()),
    };
    Ok(config.marked_as_called())
}
