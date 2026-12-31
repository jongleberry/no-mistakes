use super::super::{expression_object, shared, Ctx};
use super::wrangler::{self, abs_dep, dynamic_dep, WranglerEnv};
use super::{abs_from_ctx, is_nullish, lookup, path_dep, resolve_path_string};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::types::VitestSetupDependency;
use oxc_ast::ast::{Expression, ObjectExpression};
use shared::PropertyLookup;

pub(super) fn from_workers_object(
    workers: &ObjectExpression<'_>,
    workers_expr: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
    allow_config_field: bool,
) -> Vec<VitestSetupDependency> {
    let mut out = Vec::new();
    let mut has_explicit_main = false;
    let mut has_wrangler = false;
    let mut has_opaque_spread = false;
    match lookup(workers, "main", ctx) {
        PropertyLookup::Missing => {}
        PropertyLookup::Value(main_expr) => {
            if !is_nullish(shared::expression_value(main_expr, &ctx.bindings), ctx) {
                has_explicit_main = true;
                out.push(path_dep(main_expr, ctx));
            }
        }
        PropertyLookup::Invalidated { .. } | PropertyLookup::OpaqueSpread { .. } => {
            has_opaque_spread = true;
        }
    }
    match lookup(workers, "wrangler", ctx) {
        PropertyLookup::Missing => {}
        PropertyLookup::Value(wrangler_expr) => {
            let resolved = shared::expression_value(wrangler_expr, &ctx.bindings);
            if !is_nullish(resolved, ctx) {
                has_wrangler = true;
                match expression_object(resolved, &ctx.bindings) {
                    Some(wrangler) => out.extend(from_wrangler_object(
                        wrangler,
                        wrangler_expr,
                        ctx,
                        has_explicit_main,
                    )),
                    None => out.push(dynamic_dep(wrangler_expr, ctx)),
                }
            }
        }
        PropertyLookup::Invalidated { .. } | PropertyLookup::OpaqueSpread { .. } => {
            has_opaque_spread = true;
        }
    }
    if !has_wrangler && allow_config_field {
        match lookup(workers, "config", ctx) {
            PropertyLookup::Missing => {}
            PropertyLookup::Value(config_expr) => {
                if !is_nullish(shared::expression_value(config_expr, &ctx.bindings), ctx) {
                    out.extend(from_plugin_config(config_expr, ctx, has_explicit_main));
                }
            }
            PropertyLookup::Invalidated { .. } | PropertyLookup::OpaqueSpread { .. } => {
                has_opaque_spread = true;
            }
        }
    }
    if has_opaque_spread {
        out.push(dynamic_dep(workers_expr, ctx));
    }
    out
}

fn from_wrangler_object(
    wrangler: &ObjectExpression<'_>,
    wrangler_expr: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
    has_explicit_main: bool,
) -> Vec<VitestSetupDependency> {
    let config_expr = match lookup(wrangler, "configPath", ctx) {
        PropertyLookup::Missing => return Vec::new(),
        PropertyLookup::Invalidated { .. } | PropertyLookup::OpaqueSpread { .. } => {
            return vec![dynamic_dep(wrangler_expr, ctx)];
        }
        PropertyLookup::Value(expr) => expr,
    };
    if is_nullish(shared::expression_value(config_expr, &ctx.bindings), ctx) {
        return Vec::new();
    }
    let Some(raw_path) = resolve_path_string(config_expr, ctx) else {
        return vec![dynamic_dep(config_expr, ctx)];
    };
    let environment = match lookup(wrangler, "environment", ctx) {
        PropertyLookup::Missing => WranglerEnv::Default,
        PropertyLookup::Value(env_expr) => {
            let resolved = shared::expression_value(env_expr, &ctx.bindings);
            if let Some(name) = shared::optional_string(resolved, ctx.source) {
                WranglerEnv::Static(name)
            } else if is_nullish(resolved, ctx) {
                WranglerEnv::Default
            } else {
                WranglerEnv::Dynamic(env_expr)
            }
        }
        PropertyLookup::Invalidated { .. } | PropertyLookup::OpaqueSpread { .. } => {
            WranglerEnv::Dynamic(wrangler_expr)
        }
    };
    wrangler::deps(&raw_path, environment, has_explicit_main, config_expr, ctx)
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
        wrangler::deps(
            &raw_path,
            WranglerEnv::Default,
            has_explicit_main,
            config_expr,
            ctx,
        )
    } else {
        vec![abs_dep(abs_from_ctx(&raw_path, ctx), config_expr, ctx)]
    }
}
