//! Evaluates a required/imported local Jest config factory call such as
//! `module.exports = make({ setupFilesAfterEnv: [...] })` or `require("./base")({ ... })`.

mod function;

use super::super::super::shared_project_arrays as imports;
use super::spreads::Scope;
use super::{apply_object_properties, assign, factory, setup, shared, JestRawOptions};
use crate::codebase::ts_source::{line_number, unwrap_ts_wrappers};
use crate::integration_tests::runner_config::record_unresolved_jest_config;
use anyhow::Result;
use function::single_expr_function;
use oxc_ast::ast::{Expression, Program};
use oxc_span::GetSpan;
use std::collections::{BTreeMap, BTreeSet};

/// Attempt to parse `module.exports = make(arg)` when `make` resolves to a local JS/TS file.
/// Returns `Ok(Some(options))` whenever the callee resolved locally (including when it must
/// be marked unread), and `Ok(None)` when the exported expression is not a local factory call.
pub(super) fn parse_exported_factory_call(
    program: &Program<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    scope: &Scope<'_>,
) -> Result<Option<JestRawOptions>> {
    let Some(exported) = factory::exported_expression(program) else {
        return Ok(None);
    };
    let resolved = unwrap_ts_wrappers(shared::expression_value(exported, bindings));
    let Expression::CallExpression(call) = resolved else {
        return Ok(None);
    };
    let Some((path, imported)) = scope.resolve_local_import(&call.callee) else {
        return Ok(None);
    };
    let mut options = JestRawOptions::default();
    options.imported_configs.insert(path.clone());
    let caller_arg = call.arguments.first().and_then(|arg| arg.as_expression());
    let is_script = matches!(
        path.extension().and_then(|ext| ext.to_str()),
        Some("js" | "jsx" | "cjs" | "mjs" | "ts" | "tsx" | "cts" | "mts")
    );
    let evaluated = if is_script {
        imports::read_imported_program(&path, |callee_program, callee_source| {
            let callee_bindings = shared::top_level_object_bindings(callee_program);
            let callee_scope =
                Scope::new(callee_program, &path, scope.resolver(), scope.ancestors());
            let Some(fn_expr) = exported_callee(callee_program, &imported, &callee_bindings) else {
                return Ok(false);
            };
            let Some((param_name, body_expr)) = single_expr_function(fn_expr) else {
                return Ok(false);
            };
            let mut seen = BTreeSet::new();
            let ctx = FactoryCtx {
                param_name: param_name.as_deref(),
                arg: caller_arg,
                site: EvalEnv {
                    bindings,
                    source,
                    scope,
                },
                target: EvalEnv {
                    bindings: &callee_bindings,
                    source: callee_source,
                    scope: &callee_scope,
                },
            };
            apply_factory_body(body_expr, &ctx, &mut seen, &mut options)
        })
        .unwrap_or(false)
    } else {
        false
    };
    if !evaluated {
        let line = line_number(source, call.span().start) as u32;
        record_unresolved_jest_config(scope.path, line);
        options.test_match_has_dynamic = true;
        options.partly_read = true;
        setup::add(
            &mut options,
            setup::unread(None, source, resolved, scope.path, line),
        );
        if let Some(arg) = caller_arg {
            let arg_resolved = unwrap_ts_wrappers(shared::expression_value(arg, bindings));
            if let Expression::ObjectExpression(obj) = arg_resolved {
                apply_object_properties(
                    obj,
                    bindings,
                    source,
                    scope,
                    &mut BTreeSet::new(),
                    &mut options,
                )?;
            }
        }
    }
    Ok(Some(options))
}

fn exported_callee<'a>(
    program: &'a Program<'a>,
    imported: &str,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
) -> Option<&'a Expression<'a>> {
    if imported == "default" {
        let expr = factory::exported_expression(program)?;
        return Some(shared::expression_value(expr, bindings));
    }
    bindings.get(imported).copied()
}

struct EvalEnv<'a> {
    bindings: &'a BTreeMap<String, &'a Expression<'a>>,
    source: &'a str,
    scope: &'a Scope<'a>,
}

struct FactoryCtx<'a> {
    param_name: Option<&'a str>,
    arg: Option<&'a Expression<'a>>,
    site: EvalEnv<'a>,
    target: EvalEnv<'a>,
}

fn apply_factory_body(
    expr: &Expression<'_>,
    ctx: &FactoryCtx<'_>,
    seen: &mut BTreeSet<String>,
    options: &mut JestRawOptions,
) -> Result<bool> {
    let resolved = unwrap_ts_wrappers(shared::expression_value(expr, ctx.target.bindings));
    if let Expression::Identifier(id) = resolved {
        if ctx.param_name == Some(id.name.as_str()) {
            let Some(arg) = ctx.arg else {
                return Ok(true);
            };
            let arg_resolved = unwrap_ts_wrappers(shared::expression_value(arg, ctx.site.bindings));
            if let Some(assign_call) = assign::as_object_assign(arg_resolved) {
                assign::apply_object_assign(
                    assign_call,
                    ctx.site.bindings,
                    ctx.site.source,
                    ctx.site.scope,
                    seen,
                    options,
                )?;
                return Ok(true);
            }
            if let Expression::ObjectExpression(obj) = arg_resolved {
                apply_object_properties(
                    obj,
                    ctx.site.bindings,
                    ctx.site.source,
                    ctx.site.scope,
                    seen,
                    options,
                )?;
                return Ok(true);
            }
            return ctx.site.scope.apply_import(arg, options);
        }
    }
    if let Some(assign_call) = assign::as_object_assign(resolved) {
        for argument in &assign_call.arguments {
            let Some(arg_expr) = argument.as_expression() else {
                return Ok(false);
            };
            if !apply_factory_body(arg_expr, ctx, seen, options)? {
                return Ok(false);
            }
        }
        return Ok(true);
    }
    if let Expression::ObjectExpression(obj) = resolved {
        apply_object_properties(
            obj,
            ctx.target.bindings,
            ctx.target.source,
            ctx.target.scope,
            seen,
            options,
        )?;
        return Ok(true);
    }
    Ok(false)
}
