//! Extracts Cloudflare Workers Vitest inputs from `poolOptions.workers` and
//! `@cloudflare/vitest-pool-workers` / `@cloudflare/vitest-plugin` `cloudflareTest(...)`
//! so edits to a Wrangler config or Worker entrypoint (and its imports) select tests.

use super::super::{shared, Ctx};
use super::setup_paths;
use crate::codebase::ts_resolver::normalize_path;
use crate::integration_tests::types::{VitestSetupDependency, VitestSetupField};
use oxc_ast::ast::Expression;
use shared::PropertyLookup;
use std::path::{Path, PathBuf};

mod local_modules;
mod model;
mod options;
mod plugins;
mod resolve;
mod wrangler;
pub(super) use local_modules::is_workers_pool_expr;
use local_modules::LocalCloudflare;
pub(in crate::integration_tests::test_config) use model::{WorkersPluginInputs, WorkersPoolInputs};
use options::from_workers_object;
pub(super) use plugins::from_plugins;
use resolve::{clean_bindings, config_object, is_nullish, lookup, resolve_binding, Binding};
use wrangler::{abs_dep, dynamic_dep, dynamic_dep_with_trigger};

pub(super) fn from_pool_options<'a>(
    value: &'a Expression<'a>,
    ctx: &Ctx<'a, '_>,
) -> WorkersPoolInputs {
    let field = VitestSetupField::PoolOptionsWorkers;
    let safe = clean_bindings(ctx);
    let mut out = WorkersPoolInputs::default();
    let pool = match config_object(value, &safe, ctx) {
        Err(()) => {
            let eager =
                has_workers_pool_import(ctx) || resolve::initial_binding_has_workers(value, ctx);
            push_fallback(&mut out, value, field, eager, ctx);
            return out;
        }
        Ok(None) => {
            push_fallback(&mut out, value, field, has_workers_pool_import(ctx), ctx);
            return out;
        }
        Ok(Some(pool)) => pool,
    };
    match lookup(pool, "workers", &safe, ctx) {
        PropertyLookup::Missing => out,
        PropertyLookup::Value(workers_expr) => match resolve_binding(workers_expr, ctx) {
            Binding::Reassigned | Binding::Cycle => {
                out.extra.push(dynamic_dep(workers_expr, field, ctx));
                out
            }
            Binding::Resolved(resolved) if is_nullish(resolved, ctx) => out,
            Binding::Resolved(_) => match config_object(workers_expr, &safe, ctx) {
                Ok(Some(workers)) => {
                    from_workers_object(workers, workers_expr, &safe, field, ctx, false)
                }
                Ok(None) | Err(()) => {
                    out.extra.push(dynamic_dep(workers_expr, field, ctx));
                    out
                }
            },
        },
        PropertyLookup::OpaqueSpread { last_explicit, .. } => {
            let eager = last_explicit.is_some() || has_workers_pool_import(ctx);
            push_fallback(&mut out, value, field, eager, ctx);
            out
        }
        PropertyLookup::Invalidated { .. } => {
            let eager = resolve::object_has_key(pool, "workers") || has_workers_pool_import(ctx);
            push_fallback(&mut out, value, field, eager, ctx);
            out
        }
    }
}

fn push_fallback(
    out: &mut WorkersPoolInputs,
    expr: &Expression<'_>,
    field: VitestSetupField,
    eager: bool,
    ctx: &Ctx<'_, '_>,
) {
    if eager {
        out.extra.push(dynamic_dep(expr, field, ctx));
    } else if let Some(LocalCloudflare::Uses(path)) =
        local_modules::classify_expr_local_cloudflare(expr, ctx)
    {
        out.extra
            .push(dynamic_dep_with_trigger(expr, &path, field, ctx));
    } else {
        out.gated_dynamic.push(dynamic_dep(expr, field, ctx));
    }
}

fn has_workers_pool_import(ctx: &Ctx<'_, '_>) -> bool {
    ctx.imports
        .values()
        .any(|i| local_modules::is_workers_pool_specifier(&i.source))
}

fn abs_from_ctx(raw: &str, ctx: &Ctx<'_, '_>) -> PathBuf {
    normalize_path(&ctx.path.parent().unwrap_or(Path::new(".")).join(raw))
}

fn path_dep<'a>(
    expr: &'a Expression<'a>,
    field: VitestSetupField,
    ctx: &Ctx<'a, '_>,
) -> VitestSetupDependency {
    match resolve::resolve_path_string(expr, ctx) {
        Some(raw) => abs_dep(abs_from_ctx(&raw, ctx), expr, field, ctx),
        None => dynamic_dep(expr, field, ctx),
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod merge_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests_edge_cases;
