use super::super::super::super::{shared, Ctx};
use super::super::abs_from_ctx;
use super::super::model::{WorkersPoolInputs, WorkersWranglerConfig, WorkersWranglerEnv};
use super::super::resolve::{self, is_nullish, lookup, resolve_binding, Binding};
use super::super::wrangler::{self, abs_dep, dynamic_dep};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::types::{VitestSetupDependency, VitestSetupField};
use oxc_ast::ast::{Expression, ObjectExpression};
use shared::PropertyLookup;
use std::collections::BTreeMap;

pub(super) fn apply_wrangler_object<'a>(
    wrangler: &'a ObjectExpression<'a>,
    wrangler_expr: &'a Expression<'a>,
    safe: &BTreeMap<String, &'a Expression<'a>>,
    field: VitestSetupField,
    ctx: &Ctx<'a, '_>,
    out: &mut WorkersPoolInputs,
) {
    match lookup(wrangler, "configPath", safe, ctx) {
        PropertyLookup::Missing => {}
        PropertyLookup::Invalidated { .. } | PropertyLookup::OpaqueSpread { .. } => {
            out.wrangler_config = Some(WorkersWranglerConfig::Dynamic(Box::new(dynamic_dep(
                wrangler_expr,
                field,
                ctx,
            ))));
        }
        PropertyLookup::Value(expr) => match resolve_binding(expr, ctx) {
            Binding::Reassigned | Binding::Cycle => {
                out.wrangler_config = Some(WorkersWranglerConfig::Dynamic(Box::new(dynamic_dep(
                    expr, field, ctx,
                ))));
            }
            Binding::Resolved(resolved) if is_nullish(resolved, ctx) => {}
            Binding::Resolved(_) => match resolve::resolve_path_string(expr, ctx) {
                Some(raw) => {
                    out.wrangler_config = Some(wrangler::static_config(&raw, expr, field, ctx));
                }
                None => {
                    out.wrangler_config = Some(WorkersWranglerConfig::Dynamic(Box::new(
                        dynamic_dep(expr, field, ctx),
                    )));
                }
            },
        },
    }
    match lookup(wrangler, "environment", safe, ctx) {
        PropertyLookup::Missing => {}
        PropertyLookup::Invalidated { .. } | PropertyLookup::OpaqueSpread { .. } => {
            out.wrangler_env = Some(WorkersWranglerEnv::Dynamic(Box::new(dynamic_dep(
                wrangler_expr,
                field,
                ctx,
            ))));
        }
        PropertyLookup::Value(expr) => match resolve_binding(expr, ctx) {
            Binding::Reassigned | Binding::Cycle => {
                out.wrangler_env = Some(WorkersWranglerEnv::Dynamic(Box::new(dynamic_dep(
                    expr, field, ctx,
                ))));
            }
            Binding::Resolved(resolved) => {
                if let Some(name) = shared::optional_string(resolved, ctx.source) {
                    out.wrangler_env = Some(WorkersWranglerEnv::Static(name));
                } else if !is_nullish(resolved, ctx) {
                    out.wrangler_env = Some(WorkersWranglerEnv::Dynamic(Box::new(dynamic_dep(
                        expr, field, ctx,
                    ))));
                }
            }
        },
    }
}

pub(super) fn apply_plugin_config<'a>(
    config_expr: &'a Expression<'a>,
    field: VitestSetupField,
    ctx: &Ctx<'a, '_>,
    out: &mut WorkersPoolInputs,
) {
    let Binding::Resolved(resolved) = resolve_binding(config_expr, ctx) else {
        out.extra.push(dynamic_dep(config_expr, field, ctx));
        return;
    };
    if let Expression::BooleanLiteral(flag) = unwrap_ts_wrappers(resolved) {
        if flag.value {
            out.extra.push(dynamic_dep(config_expr, field, ctx));
        }
        return;
    }
    let Some(raw_path) = resolve::resolve_path_string(config_expr, ctx) else {
        out.extra.push(dynamic_dep(config_expr, field, ctx));
        return;
    };
    if wrangler::is_config_path(&raw_path) {
        out.wrangler_config = Some(wrangler::static_config(&raw_path, config_expr, field, ctx));
    } else {
        let dep: VitestSetupDependency =
            abs_dep(abs_from_ctx(&raw_path, ctx), config_expr, field, ctx);
        out.extra.push(dep);
    }
}
