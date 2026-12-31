//! Extracts Cloudflare Workers Vitest inputs from `poolOptions.workers` and
//! `@cloudflare/vitest-pool-workers` / `@cloudflare/vitest-plugin` `cloudflareTest(...)`
//! so edits to a Wrangler config or Worker entrypoint (and its imports) select tests.

use super::super::{shared, Ctx};
use super::{expression_object, setup_paths};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::types::VitestSetupDependency;
use oxc_ast::ast::{ArrayExpressionElement, Expression, ObjectExpression, ObjectPropertyKind};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

mod wrangler;
use wrangler::{abs_dep, dynamic_dep};

pub(super) fn from_pool_options(
    value: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
) -> Vec<VitestSetupDependency> {
    let mut seen = BTreeSet::new();
    let Some(pool) = shared::expression_config_object(value, &ctx.bindings, &mut seen) else {
        return Vec::new();
    };
    let Some(workers_expr) = find_object_property(pool, "workers") else {
        return Vec::new();
    };
    let resolved = shared::expression_value(workers_expr, &ctx.bindings);
    let Some(workers) = expression_object(resolved, &ctx.bindings) else {
        return vec![dynamic_dep(workers_expr, ctx)];
    };
    from_workers_object(workers, ctx, false)
}

pub(super) fn from_plugins(
    value: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
) -> Vec<VitestSetupDependency> {
    let resolved = shared::expression_value(value, &ctx.bindings);
    let Expression::ArrayExpression(array) = unwrap_ts_wrappers(resolved) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for element in &array.elements {
        if matches!(
            element,
            ArrayExpressionElement::Elision(_) | ArrayExpressionElement::SpreadElement(_)
        ) {
            continue;
        }
        let Some(expr) = element.as_expression() else {
            continue;
        };
        let Expression::CallExpression(call) = unwrap_ts_wrappers(expr) else {
            continue;
        };
        if !is_cloudflare_test_call(&call.callee, ctx) {
            continue;
        }
        let Some(arg) = call.arguments.first().and_then(|a| a.as_expression()) else {
            continue;
        };
        let arg_resolved = shared::expression_value(arg, &ctx.bindings);
        match expression_object(arg_resolved, &ctx.bindings) {
            Some(options) => out.extend(from_workers_object(options, ctx, true)),
            None => out.push(dynamic_dep(arg, ctx)),
        }
    }
    out
}

fn is_cloudflare_test_call(callee: &Expression<'_>, ctx: &Ctx<'_, '_>) -> bool {
    let Expression::Identifier(ident) = unwrap_ts_wrappers(callee) else {
        return false;
    };
    let name = ident.name.as_str();
    if ctx.reassigned.contains(name) {
        return false;
    }
    ctx.imports.get(name).is_some_and(|import| {
        matches!(
            import.source.as_str(),
            "@cloudflare/vitest-pool-workers" | "@cloudflare/vitest-plugin"
        ) && import.imported == "cloudflareTest"
    })
}

fn from_workers_object(
    workers: &ObjectExpression<'_>,
    ctx: &Ctx<'_, '_>,
    allow_config_field: bool,
) -> Vec<VitestSetupDependency> {
    let mut out = Vec::new();
    let mut has_explicit_main = false;
    if let Some(main_expr) = find_object_property(workers, "main") {
        has_explicit_main = true;
        out.push(path_dep(main_expr, ctx));
    }
    if let Some(wrangler_expr) = find_object_property(workers, "wrangler") {
        let resolved = shared::expression_value(wrangler_expr, &ctx.bindings);
        match expression_object(resolved, &ctx.bindings) {
            Some(wrangler) => out.extend(from_wrangler_object(wrangler, ctx, has_explicit_main)),
            None => out.push(dynamic_dep(wrangler_expr, ctx)),
        }
    } else if allow_config_field {
        if let Some(config_expr) = find_object_property(workers, "config") {
            out.extend(from_plugin_config(config_expr, ctx, has_explicit_main));
        }
    }
    out
}

fn from_wrangler_object(
    wrangler: &ObjectExpression<'_>,
    ctx: &Ctx<'_, '_>,
    has_explicit_main: bool,
) -> Vec<VitestSetupDependency> {
    let Some(config_expr) = find_object_property(wrangler, "configPath") else {
        return Vec::new();
    };
    let environment = find_object_property(wrangler, "environment").and_then(|expr| {
        shared::optional_string(shared::expression_value(expr, &ctx.bindings), ctx.source)
    });
    let Some(raw_path) = resolve_path_string(config_expr, ctx) else {
        return vec![dynamic_dep(config_expr, ctx)];
    };
    wrangler::deps(
        &raw_path,
        environment.as_deref(),
        has_explicit_main,
        config_expr,
        ctx,
    )
}

fn from_plugin_config(
    config_expr: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
    has_explicit_main: bool,
) -> Vec<VitestSetupDependency> {
    let resolved = shared::expression_value(config_expr, &ctx.bindings);
    if let Expression::BooleanLiteral(flag) = unwrap_ts_wrappers(resolved) {
        return if flag.value {
            vec![dynamic_dep(config_expr, ctx)]
        } else {
            Vec::new()
        };
    }
    let Some(raw_path) = resolve_path_string(config_expr, ctx) else {
        return vec![dynamic_dep(config_expr, ctx)];
    };
    if wrangler::is_config_path(&raw_path) {
        wrangler::deps(&raw_path, None, has_explicit_main, config_expr, ctx)
    } else {
        vec![abs_dep(abs_from_ctx(&raw_path, ctx), config_expr, ctx)]
    }
}

fn find_object_property<'a>(
    object: &'a ObjectExpression<'a>,
    key: &str,
) -> Option<&'a Expression<'a>> {
    object.properties.iter().rev().find_map(|prop| {
        let ObjectPropertyKind::ObjectProperty(prop) = prop else {
            return None;
        };
        (shared::property_key_name(&prop.key).as_deref() == Some(key)).then_some(&prop.value)
    })
}

fn resolve_path_string(expr: &Expression<'_>, ctx: &Ctx<'_, '_>) -> Option<String> {
    let resolved = shared::expression_value(expr, &ctx.bindings);
    shared::optional_string(resolved, ctx.source).or_else(|| setup_paths::filename(resolved, ctx))
}

fn abs_from_ctx(raw: &str, ctx: &Ctx<'_, '_>) -> PathBuf {
    normalize_path(&ctx.path.parent().unwrap_or(Path::new(".")).join(raw))
}

fn path_dep(expr: &Expression<'_>, ctx: &Ctx<'_, '_>) -> VitestSetupDependency {
    match resolve_path_string(expr, ctx) {
        Some(raw) => abs_dep(abs_from_ctx(&raw, ctx), expr, ctx),
        None => dynamic_dep(expr, ctx),
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
