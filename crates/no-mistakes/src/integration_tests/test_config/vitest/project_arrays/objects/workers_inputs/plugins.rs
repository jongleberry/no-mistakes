use super::super::Ctx;
use super::local_modules::{self, LocalCloudflare};
use super::model::WorkersPluginInputs;
use super::options::from_workers_object;
use super::resolve::{clean_bindings, config_object, is_nullish, resolve_binding, Binding};
use super::wrangler::{dynamic_dep, dynamic_dep_with_trigger};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::types::VitestSetupField;
use oxc_ast::ast::{ArrayExpressionElement, Expression};
use std::collections::{BTreeMap, BTreeSet};

mod matchers;
use matchers::{
    has_cloudflare_plugin_import, is_cloudflare_test_call, is_external_package_call,
    is_external_package_ident,
};

pub(in super::super) fn from_plugins<'a>(
    value: &'a Expression<'a>,
    ctx: &Ctx<'a, '_>,
) -> WorkersPluginInputs {
    let has_cf = has_cloudflare_plugin_import(ctx);
    let safe = clean_bindings(ctx);
    let mut out = WorkersPluginInputs::default();
    let mut array_seen = BTreeSet::new();
    collect_plugin_array(value, &safe, has_cf, ctx, &mut array_seen, &mut out);
    out
}

fn record_dynamic(
    expr: &Expression<'_>,
    has_cf: bool,
    ctx: &Ctx<'_, '_>,
    out: &mut WorkersPluginInputs,
) {
    let field = VitestSetupField::CloudflareTest;
    if has_cf {
        out.deps.push(dynamic_dep(expr, field, ctx));
        return;
    }
    match local_modules::classify_expr_local_cloudflare(expr, ctx) {
        Some(LocalCloudflare::Uses(path)) => {
            out.deps
                .push(dynamic_dep_with_trigger(expr, &path, field, ctx));
        }
        Some(LocalCloudflare::None) => {}
        Some(LocalCloudflare::Unknown) | None => {
            out.gated_dynamic.push(dynamic_dep(expr, field, ctx));
        }
    }
}

fn collect_plugin_array<'a>(
    expr: &'a Expression<'a>,
    safe: &BTreeMap<String, &'a Expression<'a>>,
    has_cf: bool,
    ctx: &Ctx<'a, '_>,
    array_seen: &mut BTreeSet<&'a str>,
    out: &mut WorkersPluginInputs,
) {
    let inserted = match unwrap_ts_wrappers(expr) {
        Expression::Identifier(id) => {
            let name = id.name.as_str();
            if !array_seen.insert(name) {
                record_dynamic(expr, has_cf, ctx, out);
                return;
            }
            Some(name)
        }
        _ => None,
    };
    match resolve_binding(expr, ctx) {
        Binding::Reassigned | Binding::Cycle => record_dynamic(expr, has_cf, ctx, out),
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
                                        has_cf,
                                        ctx,
                                        array_seen,
                                        out,
                                    );
                                }
                                _ => record_dynamic(&spread.argument, has_cf, ctx, out),
                            }
                        }
                        other => {
                            if let Some(item) = other.as_expression() {
                                collect_plugin_item(item, safe, has_cf, ctx, array_seen, out);
                            }
                        }
                    }
                }
            }
            _ => record_dynamic(expr, has_cf, ctx, out),
        },
    }
    if let Some(name) = inserted {
        array_seen.remove(name);
    }
}

fn collect_plugin_item<'a>(
    item: &'a Expression<'a>,
    safe: &BTreeMap<String, &'a Expression<'a>>,
    has_cf: bool,
    ctx: &Ctx<'a, '_>,
    array_seen: &mut BTreeSet<&'a str>,
    out: &mut WorkersPluginInputs,
) {
    let field = VitestSetupField::CloudflareTest;
    match resolve_binding(item, ctx) {
        Binding::Reassigned | Binding::Cycle => record_dynamic(item, has_cf, ctx, out),
        Binding::Resolved(resolved) => match unwrap_ts_wrappers(resolved) {
            Expression::CallExpression(call) => {
                if is_cloudflare_test_call(&call.callee, ctx) {
                    let Some(first) = call.arguments.first() else {
                        return;
                    };
                    let Some(arg) = first.as_expression() else {
                        out.deps.push(dynamic_dep(resolved, field, ctx));
                        return;
                    };
                    match config_object(arg, safe, ctx) {
                        Ok(Some(options)) => {
                            let inputs = from_workers_object(options, arg, safe, field, ctx, true);
                            out.deps.extend(inputs.into_dependencies(false));
                        }
                        Ok(None) | Err(()) => out.deps.push(dynamic_dep(arg, field, ctx)),
                    }
                } else if !is_external_package_call(&call.callee, ctx) {
                    record_dynamic(item, has_cf, ctx, out);
                }
            }
            Expression::ArrayExpression(_) => {
                collect_plugin_array(resolved, safe, has_cf, ctx, array_seen, out);
            }
            Expression::ObjectExpression(_)
            | Expression::NullLiteral(_)
            | Expression::BooleanLiteral(_) => {}
            Expression::Identifier(id)
                if is_nullish(resolved, ctx)
                    || is_external_package_ident(id.name.as_str(), ctx) => {}
            _ => record_dynamic(item, has_cf, ctx, out),
        },
    }
}
