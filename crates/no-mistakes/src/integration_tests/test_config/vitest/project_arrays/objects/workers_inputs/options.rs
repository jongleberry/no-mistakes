use super::super::{shared, Ctx};
use super::resolve::{self, config_object, is_nullish, lookup, resolve_binding, Binding};
use super::wrangler::{self, abs_dep, dynamic_dep, WranglerEnv};
use super::{abs_from_ctx, path_dep};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::types::{VitestSetupDependency, VitestSetupField};
use oxc_ast::ast::{Expression, ObjectExpression};
use shared::PropertyLookup;
use std::collections::BTreeMap;

pub(super) fn from_workers_object<'a>(
    workers: &'a ObjectExpression<'a>,
    workers_expr: &'a Expression<'a>,
    safe: &BTreeMap<String, &'a Expression<'a>>,
    field: VitestSetupField,
    ctx: &Ctx<'a, '_>,
    allow_config_field: bool,
) -> Vec<VitestSetupDependency> {
    let mut out = Vec::new();
    let mut has_explicit_main = false;
    let mut has_wrangler = false;
    let mut has_opaque_spread = false;
    match lookup(workers, "main", safe, ctx) {
        PropertyLookup::Missing => {}
        PropertyLookup::Value(main_expr) => match resolve_binding(main_expr, ctx) {
            Binding::Reassigned | Binding::Cycle => out.push(dynamic_dep(main_expr, field, ctx)),
            Binding::Resolved(resolved) if !is_nullish(resolved, ctx) => {
                has_explicit_main = true;
                out.push(path_dep(main_expr, field, ctx));
            }
            Binding::Resolved(_) => {}
        },
        PropertyLookup::Invalidated { .. } | PropertyLookup::OpaqueSpread { .. } => {
            has_opaque_spread = true;
        }
    }
    match lookup(workers, "wrangler", safe, ctx) {
        PropertyLookup::Missing => {}
        PropertyLookup::Value(wrangler_expr) => match resolve_binding(wrangler_expr, ctx) {
            Binding::Reassigned | Binding::Cycle => {
                has_wrangler = true;
                out.push(dynamic_dep(wrangler_expr, field, ctx));
            }
            Binding::Resolved(resolved) if !is_nullish(resolved, ctx) => {
                has_wrangler = true;
                match config_object(wrangler_expr, safe, ctx) {
                    Ok(Some(wrangler)) => out.extend(from_wrangler_object(
                        wrangler,
                        wrangler_expr,
                        safe,
                        field,
                        ctx,
                        has_explicit_main,
                    )),
                    Ok(None) | Err(()) => out.push(dynamic_dep(wrangler_expr, field, ctx)),
                }
            }
            Binding::Resolved(_) => {}
        },
        PropertyLookup::Invalidated { .. } | PropertyLookup::OpaqueSpread { .. } => {
            has_opaque_spread = true;
        }
    }
    if !has_wrangler && allow_config_field {
        match lookup(workers, "config", safe, ctx) {
            PropertyLookup::Missing => {}
            PropertyLookup::Value(config_expr) => match resolve_binding(config_expr, ctx) {
                Binding::Reassigned | Binding::Cycle => {
                    out.push(dynamic_dep(config_expr, field, ctx));
                }
                Binding::Resolved(resolved) if !is_nullish(resolved, ctx) => {
                    out.extend(from_plugin_config(
                        config_expr,
                        field,
                        ctx,
                        has_explicit_main,
                    ));
                }
                Binding::Resolved(_) => {}
            },
            PropertyLookup::Invalidated { .. } | PropertyLookup::OpaqueSpread { .. } => {
                has_opaque_spread = true;
            }
        }
    }
    if has_opaque_spread {
        out.push(dynamic_dep(workers_expr, field, ctx));
    }
    out
}

fn from_wrangler_object<'a>(
    wrangler: &'a ObjectExpression<'a>,
    wrangler_expr: &'a Expression<'a>,
    safe: &BTreeMap<String, &'a Expression<'a>>,
    field: VitestSetupField,
    ctx: &Ctx<'a, '_>,
    has_explicit_main: bool,
) -> Vec<VitestSetupDependency> {
    let config_expr = match lookup(wrangler, "configPath", safe, ctx) {
        PropertyLookup::Missing => return Vec::new(),
        PropertyLookup::Invalidated { .. } | PropertyLookup::OpaqueSpread { .. } => {
            return vec![dynamic_dep(wrangler_expr, field, ctx)];
        }
        PropertyLookup::Value(expr) => expr,
    };
    match resolve_binding(config_expr, ctx) {
        Binding::Reassigned | Binding::Cycle => return vec![dynamic_dep(config_expr, field, ctx)],
        Binding::Resolved(resolved) if is_nullish(resolved, ctx) => return Vec::new(),
        Binding::Resolved(_) => {}
    }
    let Some(raw_path) = resolve::resolve_path_string(config_expr, ctx) else {
        return vec![dynamic_dep(config_expr, field, ctx)];
    };
    let environment = match lookup(wrangler, "environment", safe, ctx) {
        PropertyLookup::Missing => WranglerEnv::Default,
        PropertyLookup::Value(env_expr) => match resolve_binding(env_expr, ctx) {
            Binding::Reassigned | Binding::Cycle => WranglerEnv::Dynamic(env_expr),
            Binding::Resolved(resolved) => {
                if let Some(name) = shared::optional_string(resolved, ctx.source) {
                    WranglerEnv::Static(name)
                } else if is_nullish(resolved, ctx) {
                    WranglerEnv::Default
                } else {
                    WranglerEnv::Dynamic(env_expr)
                }
            }
        },
        PropertyLookup::Invalidated { .. } | PropertyLookup::OpaqueSpread { .. } => {
            WranglerEnv::Dynamic(wrangler_expr)
        }
    };
    wrangler::deps(
        &raw_path,
        environment,
        has_explicit_main,
        config_expr,
        field,
        ctx,
    )
}

fn from_plugin_config<'a>(
    config_expr: &'a Expression<'a>,
    field: VitestSetupField,
    ctx: &Ctx<'a, '_>,
    has_explicit_main: bool,
) -> Vec<VitestSetupDependency> {
    let Binding::Resolved(resolved) = resolve_binding(config_expr, ctx) else {
        return vec![dynamic_dep(config_expr, field, ctx)];
    };
    if let Expression::BooleanLiteral(flag) = unwrap_ts_wrappers(resolved) {
        return if flag.value {
            vec![dynamic_dep(config_expr, field, ctx)]
        } else {
            Vec::new()
        };
    }
    let Some(raw_path) = resolve::resolve_path_string(config_expr, ctx) else {
        return vec![dynamic_dep(config_expr, field, ctx)];
    };
    if wrangler::is_config_path(&raw_path) {
        wrangler::deps(
            &raw_path,
            WranglerEnv::Default,
            has_explicit_main,
            config_expr,
            field,
            ctx,
        )
    } else {
        vec![abs_dep(
            abs_from_ctx(&raw_path, ctx),
            config_expr,
            field,
            ctx,
        )]
    }
}
