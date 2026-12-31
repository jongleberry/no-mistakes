use super::super::{shared, Ctx};
use super::options::from_workers_object;
use super::resolve::{clean_bindings, config_object, is_nullish, resolve_binding, Binding};
use super::wrangler::dynamic_dep;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::types::{VitestSetupDependency, VitestSetupField};
use oxc_ast::ast::{ArrayExpressionElement, Expression};
use std::collections::{BTreeMap, BTreeSet};

pub(in super::super) fn from_plugins<'a>(
    value: &'a Expression<'a>,
    ctx: &Ctx<'a, '_>,
) -> Vec<VitestSetupDependency> {
    if !has_cloudflare_plugin_import(ctx) {
        return Vec::new();
    }
    let safe = clean_bindings(ctx);
    let mut out = Vec::new();
    let mut array_seen = BTreeSet::new();
    collect_plugin_array(value, &safe, ctx, &mut array_seen, &mut out);
    out
}

fn is_cloudflare_source(source: &str) -> bool {
    matches!(
        source,
        "@cloudflare/vitest-pool-workers" | "@cloudflare/vitest-plugin"
    )
}

fn has_cloudflare_plugin_import(ctx: &Ctx<'_, '_>) -> bool {
    ctx.imports.values().any(|import| {
        is_cloudflare_source(import.source.as_str())
            && matches!(import.imported.as_str(), "cloudflareTest" | "*")
    })
}

fn collect_plugin_array<'a>(
    expr: &'a Expression<'a>,
    safe: &BTreeMap<String, &'a Expression<'a>>,
    ctx: &Ctx<'a, '_>,
    array_seen: &mut BTreeSet<&'a str>,
    out: &mut Vec<VitestSetupDependency>,
) {
    let field = VitestSetupField::CloudflareTest;
    let inserted = match unwrap_ts_wrappers(expr) {
        Expression::Identifier(id) => {
            let name = id.name.as_str();
            if !array_seen.insert(name) {
                out.push(dynamic_dep(expr, field, ctx));
                return;
            }
            Some(name)
        }
        _ => None,
    };
    match resolve_binding(expr, ctx) {
        Binding::Reassigned | Binding::Cycle => out.push(dynamic_dep(expr, field, ctx)),
        Binding::Resolved(resolved) => match unwrap_ts_wrappers(resolved) {
            Expression::ArrayExpression(array) => {
                for element in &array.elements {
                    match element {
                        ArrayExpressionElement::Elision(_) => {}
                        ArrayExpressionElement::SpreadElement(spread) => {
                            match resolve_binding(&spread.argument, ctx) {
                                Binding::Resolved(inner)
                                    if matches!(
                                        unwrap_ts_wrappers(inner),
                                        Expression::ArrayExpression(_)
                                    ) =>
                                {
                                    collect_plugin_array(
                                        &spread.argument,
                                        safe,
                                        ctx,
                                        array_seen,
                                        out,
                                    );
                                }
                                _ => out.push(dynamic_dep(&spread.argument, field, ctx)),
                            }
                        }
                        other => {
                            if let Some(item) = other.as_expression() {
                                collect_plugin_item(item, safe, ctx, array_seen, out);
                            }
                        }
                    }
                }
            }
            _ => out.push(dynamic_dep(expr, field, ctx)),
        },
    }
    if let Some(name) = inserted {
        array_seen.remove(name);
    }
}

fn collect_plugin_item<'a>(
    item: &'a Expression<'a>,
    safe: &BTreeMap<String, &'a Expression<'a>>,
    ctx: &Ctx<'a, '_>,
    array_seen: &mut BTreeSet<&'a str>,
    out: &mut Vec<VitestSetupDependency>,
) {
    let field = VitestSetupField::CloudflareTest;
    match resolve_binding(item, ctx) {
        Binding::Reassigned | Binding::Cycle => out.push(dynamic_dep(item, field, ctx)),
        Binding::Resolved(resolved) => match unwrap_ts_wrappers(resolved) {
            Expression::CallExpression(call) => {
                if is_cloudflare_test_call(&call.callee, ctx) {
                    let Some(arg) = call.arguments.first().and_then(|a| a.as_expression()) else {
                        return;
                    };
                    match config_object(arg, safe, ctx) {
                        Ok(Some(options)) => {
                            out.extend(from_workers_object(options, arg, safe, field, ctx, true));
                        }
                        Ok(None) | Err(()) => out.push(dynamic_dep(arg, field, ctx)),
                    }
                } else if !is_external_package_call(&call.callee, ctx) {
                    out.push(dynamic_dep(item, field, ctx));
                }
            }
            Expression::ArrayExpression(_) => {
                collect_plugin_array(resolved, safe, ctx, array_seen, out);
            }
            Expression::ObjectExpression(_)
            | Expression::NullLiteral(_)
            | Expression::BooleanLiteral(_) => {}
            Expression::Identifier(id)
                if is_nullish(resolved, ctx)
                    || is_external_package_ident(id.name.as_str(), ctx) => {}
            _ => out.push(dynamic_dep(item, field, ctx)),
        },
    }
}

fn is_cloudflare_namespace(expr: &Expression<'_>, ctx: &Ctx<'_, '_>) -> bool {
    let Expression::Identifier(obj) = unwrap_ts_wrappers(expr) else {
        return false;
    };
    let name = obj.name.as_str();
    !ctx.reassigned.contains(name)
        && ctx.imports.get(name).is_some_and(|import| {
            is_cloudflare_source(import.source.as_str()) && import.imported == "*"
        })
}

fn is_cloudflare_test_call(callee: &Expression<'_>, ctx: &Ctx<'_, '_>) -> bool {
    match unwrap_ts_wrappers(callee) {
        Expression::Identifier(ident) => {
            let name = ident.name.as_str();
            !ctx.reassigned.contains(name)
                && ctx.imports.get(name).is_some_and(|import| {
                    is_cloudflare_source(import.source.as_str())
                        && import.imported == "cloudflareTest"
                })
        }
        Expression::StaticMemberExpression(member) => {
            member.property.name == "cloudflareTest" && is_cloudflare_namespace(&member.object, ctx)
        }
        Expression::ComputedMemberExpression(member) => {
            shared::optional_string(unwrap_ts_wrappers(&member.expression), ctx.source).as_deref()
                == Some("cloudflareTest")
                && is_cloudflare_namespace(&member.object, ctx)
        }
        _ => false,
    }
}

fn is_external_package_ident(name: &str, ctx: &Ctx<'_, '_>) -> bool {
    !ctx.reassigned.contains(name)
        && ctx
            .imports
            .get(name)
            .is_some_and(|import| !import.source.starts_with('.'))
}

fn is_external_package_call(callee: &Expression<'_>, ctx: &Ctx<'_, '_>) -> bool {
    match unwrap_ts_wrappers(callee) {
        Expression::Identifier(ident) => is_external_package_ident(ident.name.as_str(), ctx),
        Expression::StaticMemberExpression(member) => {
            let Expression::Identifier(obj) = unwrap_ts_wrappers(&member.object) else {
                return false;
            };
            let name = obj.name.as_str();
            !ctx.reassigned.contains(name)
                && ctx.imports.get(name).is_some_and(|import| {
                    import.imported == "*"
                        && !import.source.starts_with('.')
                        && !is_cloudflare_source(import.source.as_str())
                })
        }
        _ => false,
    }
}
