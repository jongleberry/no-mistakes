//! Extracts Cloudflare Workers Vitest inputs from `poolOptions.workers` and
//! `@cloudflare/vitest-pool-workers` / `@cloudflare/vitest-plugin` `cloudflareTest(...)`
//! so edits to a Wrangler config or Worker entrypoint (and its imports) select tests.

use super::super::{shared, Ctx};
use super::{expression_object, setup_paths};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::types::VitestSetupDependency;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};
use shared::PropertyLookup;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

mod options;
mod plugins;
mod wrangler;
use options::from_workers_object;
pub(super) use plugins::from_plugins;
use wrangler::{abs_dep, dynamic_dep};

pub(super) fn from_pool_options<'a>(
    value: &'a Expression<'a>,
    ctx: &Ctx<'a, '_>,
) -> Vec<VitestSetupDependency> {
    let mut seen = BTreeSet::new();
    let Some(pool) = shared::expression_config_object(value, &ctx.bindings, &mut seen) else {
        return dynamic_if_workers_pool(value, ctx);
    };
    match lookup(pool, "workers", ctx) {
        PropertyLookup::Missing => Vec::new(),
        PropertyLookup::Value(workers_expr) => {
            let resolved = shared::expression_value(workers_expr, &ctx.bindings);
            if is_nullish(resolved, ctx) {
                return Vec::new();
            }
            match expression_object(resolved, &ctx.bindings) {
                Some(workers) => from_workers_object(workers, workers_expr, ctx, false),
                None => vec![dynamic_dep(workers_expr, ctx)],
            }
        }
        PropertyLookup::OpaqueSpread { last_explicit, .. } => {
            if last_explicit.is_some() || has_workers_pool_import(ctx) {
                vec![dynamic_dep(value, ctx)]
            } else {
                Vec::new()
            }
        }
        PropertyLookup::Invalidated { .. } => {
            if pool_has_workers_prop(pool) || has_workers_pool_import(ctx) {
                vec![dynamic_dep(value, ctx)]
            } else {
                Vec::new()
            }
        }
    }
}

fn pool_has_workers_prop(pool: &ObjectExpression<'_>) -> bool {
    pool.properties.iter().any(|prop| {
        matches!(
            prop,
            ObjectPropertyKind::ObjectProperty(p)
                if shared::property_key_name(&p.key).as_deref() == Some("workers")
        )
    })
}

fn lookup<'a>(
    object: &'a ObjectExpression<'a>,
    key: &str,
    ctx: &Ctx<'a, '_>,
) -> PropertyLookup<'a> {
    shared::property_lookup_deep(object, key, &ctx.bindings, &ctx.reassigned)
}

fn is_nullish(expr: &Expression<'_>, ctx: &Ctx<'_, '_>) -> bool {
    match unwrap_ts_wrappers(expr) {
        Expression::NullLiteral(_) => true,
        Expression::Identifier(id) => {
            id.name == "undefined" && !ctx.bindings.contains_key("undefined")
        }
        _ => false,
    }
}

fn has_workers_pool_import(ctx: &Ctx<'_, '_>) -> bool {
    ctx.imports.values().any(|i| {
        i.source == "@cloudflare/vitest-pool-workers"
            || i.source.starts_with("@cloudflare/vitest-pool-workers/")
    })
}

fn dynamic_if_workers_pool(expr: &Expression<'_>, ctx: &Ctx<'_, '_>) -> Vec<VitestSetupDependency> {
    if has_workers_pool_import(ctx) {
        vec![dynamic_dep(expr, ctx)]
    } else {
        Vec::new()
    }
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
