use super::super::{expression_object, Ctx};
use super::is_nullish;
use super::options::from_workers_object;
use super::wrangler::dynamic_dep;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::types::VitestSetupDependency;
use oxc_ast::ast::{ArrayExpressionElement, Expression};
use std::collections::BTreeSet;

enum ResolveBinding<'a> {
    Resolved(&'a Expression<'a>),
    Reassigned,
    Cycle,
}

pub(in super::super) fn from_plugins<'a>(
    value: &'a Expression<'a>,
    ctx: &Ctx<'a, '_>,
) -> Vec<VitestSetupDependency> {
    if !has_cloudflare_plugin_import(ctx) {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut array_seen = BTreeSet::new();
    collect_plugin_array(value, ctx, &mut array_seen, &mut out);
    out
}

fn has_cloudflare_plugin_import(ctx: &Ctx<'_, '_>) -> bool {
    ctx.imports.values().any(|import| {
        matches!(
            import.source.as_str(),
            "@cloudflare/vitest-pool-workers" | "@cloudflare/vitest-plugin"
        ) && import.imported == "cloudflareTest"
    })
}

fn resolve_binding<'a>(expr: &'a Expression<'a>, ctx: &Ctx<'a, '_>) -> ResolveBinding<'a> {
    let mut current = unwrap_ts_wrappers(expr);
    let mut seen = BTreeSet::new();
    loop {
        match current {
            Expression::Identifier(id) => {
                let name = id.name.as_str();
                if ctx.reassigned.contains(name) {
                    return ResolveBinding::Reassigned;
                }
                let Some(next) = ctx.bindings.get(name) else {
                    return ResolveBinding::Resolved(current);
                };
                if !seen.insert(name) {
                    return ResolveBinding::Cycle;
                }
                current = unwrap_ts_wrappers(next);
            }
            _ => return ResolveBinding::Resolved(current),
        }
    }
}

fn collect_plugin_array<'a>(
    expr: &'a Expression<'a>,
    ctx: &Ctx<'a, '_>,
    array_seen: &mut BTreeSet<&'a str>,
    out: &mut Vec<VitestSetupDependency>,
) {
    let inserted = match unwrap_ts_wrappers(expr) {
        Expression::Identifier(id) => {
            let name = id.name.as_str();
            if !array_seen.insert(name) {
                out.push(dynamic_dep(expr, ctx));
                return;
            }
            Some(name)
        }
        _ => None,
    };
    match resolve_binding(expr, ctx) {
        ResolveBinding::Reassigned | ResolveBinding::Cycle => {
            out.push(dynamic_dep(expr, ctx));
        }
        ResolveBinding::Resolved(resolved) => match unwrap_ts_wrappers(resolved) {
            Expression::ArrayExpression(array) => {
                for element in &array.elements {
                    match element {
                        ArrayExpressionElement::Elision(_) => {}
                        ArrayExpressionElement::SpreadElement(spread) => {
                            match resolve_binding(&spread.argument, ctx) {
                                ResolveBinding::Resolved(inner)
                                    if matches!(
                                        unwrap_ts_wrappers(inner),
                                        Expression::ArrayExpression(_)
                                    ) =>
                                {
                                    collect_plugin_array(&spread.argument, ctx, array_seen, out);
                                }
                                _ => out.push(dynamic_dep(&spread.argument, ctx)),
                            }
                        }
                        other => {
                            if let Some(item) = other.as_expression() {
                                collect_plugin_item(item, ctx, array_seen, out);
                            }
                        }
                    }
                }
            }
            _ => out.push(dynamic_dep(expr, ctx)),
        },
    }
    if let Some(name) = inserted {
        array_seen.remove(name);
    }
}

fn collect_plugin_item<'a>(
    item: &'a Expression<'a>,
    ctx: &Ctx<'a, '_>,
    array_seen: &mut BTreeSet<&'a str>,
    out: &mut Vec<VitestSetupDependency>,
) {
    match resolve_binding(item, ctx) {
        ResolveBinding::Reassigned | ResolveBinding::Cycle => out.push(dynamic_dep(item, ctx)),
        ResolveBinding::Resolved(resolved) => match unwrap_ts_wrappers(resolved) {
            Expression::CallExpression(call) => {
                if is_cloudflare_test_call(&call.callee, ctx) {
                    let Some(arg) = call.arguments.first().and_then(|a| a.as_expression()) else {
                        return;
                    };
                    match resolve_binding(arg, ctx) {
                        ResolveBinding::Resolved(arg_resolved) => {
                            match expression_object(arg_resolved, &ctx.bindings) {
                                Some(options) => {
                                    out.extend(from_workers_object(options, arg, ctx, true));
                                }
                                None => out.push(dynamic_dep(arg, ctx)),
                            }
                        }
                        ResolveBinding::Reassigned | ResolveBinding::Cycle => {
                            out.push(dynamic_dep(arg, ctx));
                        }
                    }
                } else if !is_external_package_call(&call.callee, ctx) {
                    out.push(dynamic_dep(item, ctx));
                }
            }
            Expression::ArrayExpression(_) => {
                collect_plugin_array(resolved, ctx, array_seen, out);
            }
            Expression::ObjectExpression(_)
            | Expression::NullLiteral(_)
            | Expression::BooleanLiteral(_) => {}
            Expression::Identifier(id)
                if is_nullish(resolved, ctx)
                    || is_external_package_ident(id.name.as_str(), ctx) => {}
            _ => out.push(dynamic_dep(item, ctx)),
        },
    }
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

fn is_external_package_ident(name: &str, ctx: &Ctx<'_, '_>) -> bool {
    !ctx.reassigned.contains(name)
        && ctx
            .imports
            .get(name)
            .is_some_and(|import| !import.source.starts_with('.'))
}

fn is_external_package_call(callee: &Expression<'_>, ctx: &Ctx<'_, '_>) -> bool {
    let Expression::Identifier(ident) = unwrap_ts_wrappers(callee) else {
        return false;
    };
    is_external_package_ident(ident.name.as_str(), ctx)
}
