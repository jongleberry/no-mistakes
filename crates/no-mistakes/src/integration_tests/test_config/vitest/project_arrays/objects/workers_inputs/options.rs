use super::super::{shared, Ctx};
use super::model::{WorkersPoolInputs, WorkersWranglerConfig};
use super::path_dep;
use super::resolve::{config_object, is_nullish, lookup, resolve_binding, Binding};
use super::wrangler::dynamic_dep;
use crate::integration_tests::types::VitestSetupField;
use oxc_ast::ast::{Expression, ObjectExpression};
use shared::PropertyLookup;
use std::collections::BTreeMap;

mod fields;
use fields::{apply_plugin_config, apply_wrangler_object};

pub(super) fn from_workers_object<'a>(
    workers: &'a ObjectExpression<'a>,
    workers_expr: &'a Expression<'a>,
    safe: &BTreeMap<String, &'a Expression<'a>>,
    field: VitestSetupField,
    ctx: &Ctx<'a, '_>,
    allow_config_field: bool,
) -> WorkersPoolInputs {
    let mut out = WorkersPoolInputs::default();
    let mut has_wrangler = false;
    let mut has_opaque_spread = false;
    apply_main(workers, safe, field, ctx, &mut out, &mut has_opaque_spread);
    apply_wrangler(
        workers,
        safe,
        field,
        ctx,
        &mut out,
        &mut has_wrangler,
        &mut has_opaque_spread,
    );
    if !has_wrangler && allow_config_field {
        apply_config(workers, safe, field, ctx, &mut out, &mut has_opaque_spread);
    }
    if has_opaque_spread {
        out.extra.push(dynamic_dep(workers_expr, field, ctx));
    }
    out
}

fn apply_main<'a>(
    workers: &'a ObjectExpression<'a>,
    safe: &BTreeMap<String, &'a Expression<'a>>,
    field: VitestSetupField,
    ctx: &Ctx<'a, '_>,
    out: &mut WorkersPoolInputs,
    has_opaque_spread: &mut bool,
) {
    match lookup(workers, "main", safe, ctx) {
        PropertyLookup::Missing => {}
        PropertyLookup::Value(main_expr) => match resolve_binding(main_expr, ctx) {
            Binding::Reassigned | Binding::Cycle => {
                out.main = Some(dynamic_dep(main_expr, field, ctx));
            }
            Binding::Resolved(resolved) if !is_nullish(resolved, ctx) => {
                out.main = Some(path_dep(main_expr, field, ctx));
            }
            Binding::Resolved(_) => {}
        },
        PropertyLookup::Invalidated { .. } | PropertyLookup::OpaqueSpread { .. } => {
            *has_opaque_spread = true;
        }
    }
}

fn apply_wrangler<'a>(
    workers: &'a ObjectExpression<'a>,
    safe: &BTreeMap<String, &'a Expression<'a>>,
    field: VitestSetupField,
    ctx: &Ctx<'a, '_>,
    out: &mut WorkersPoolInputs,
    has_wrangler: &mut bool,
    has_opaque_spread: &mut bool,
) {
    match lookup(workers, "wrangler", safe, ctx) {
        PropertyLookup::Missing => {}
        PropertyLookup::Value(wrangler_expr) => {
            match resolve_binding(wrangler_expr, ctx) {
                Binding::Reassigned | Binding::Cycle => {
                    *has_wrangler = true;
                    out.wrangler_config = Some(WorkersWranglerConfig::Dynamic(dynamic_dep(
                        wrangler_expr,
                        field,
                        ctx,
                    )));
                }
                Binding::Resolved(resolved) if !is_nullish(resolved, ctx) => {
                    *has_wrangler = true;
                    match config_object(wrangler_expr, safe, ctx) {
                        Ok(Some(wrangler)) => {
                            apply_wrangler_object(wrangler, wrangler_expr, safe, field, ctx, out);
                        }
                        Ok(None) | Err(()) => {
                            out.wrangler_config = Some(WorkersWranglerConfig::Dynamic(
                                dynamic_dep(wrangler_expr, field, ctx),
                            ));
                        }
                    }
                }
                Binding::Resolved(_) => {}
            }
        }
        PropertyLookup::Invalidated { .. } | PropertyLookup::OpaqueSpread { .. } => {
            *has_opaque_spread = true;
        }
    }
}

fn apply_config<'a>(
    workers: &'a ObjectExpression<'a>,
    safe: &BTreeMap<String, &'a Expression<'a>>,
    field: VitestSetupField,
    ctx: &Ctx<'a, '_>,
    out: &mut WorkersPoolInputs,
    has_opaque_spread: &mut bool,
) {
    match lookup(workers, "config", safe, ctx) {
        PropertyLookup::Missing => {}
        PropertyLookup::Value(config_expr) => match resolve_binding(config_expr, ctx) {
            Binding::Reassigned | Binding::Cycle => {
                out.extra.push(dynamic_dep(config_expr, field, ctx));
            }
            Binding::Resolved(resolved) if !is_nullish(resolved, ctx) => {
                apply_plugin_config(config_expr, field, ctx, out);
            }
            Binding::Resolved(_) => {}
        },
        PropertyLookup::Invalidated { .. } | PropertyLookup::OpaqueSpread { .. } => {
            *has_opaque_spread = true;
        }
    }
}
