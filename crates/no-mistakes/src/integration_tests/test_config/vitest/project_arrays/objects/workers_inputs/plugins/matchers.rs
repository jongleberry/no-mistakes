use super::super::super::super::{shared, Ctx};
use super::super::local_modules::{is_cloudflare_plugin_specifier, is_local_import_source};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;

pub(super) fn has_cloudflare_plugin_import(ctx: &Ctx<'_, '_>) -> bool {
    ctx.imports.values().any(|import| {
        is_cloudflare_plugin_specifier(import.source.as_str())
            && matches!(import.imported.as_str(), "cloudflareTest" | "*")
    })
}

fn is_cloudflare_namespace(expr: &Expression<'_>, ctx: &Ctx<'_, '_>) -> bool {
    let Expression::Identifier(obj) = unwrap_ts_wrappers(expr) else {
        return false;
    };
    let name = obj.name.as_str();
    !ctx.reassigned.contains(name)
        && ctx.imports.get(name).is_some_and(|import| {
            is_cloudflare_plugin_specifier(import.source.as_str()) && import.imported == "*"
        })
}

pub(super) fn is_cloudflare_test_call(callee: &Expression<'_>, ctx: &Ctx<'_, '_>) -> bool {
    match unwrap_ts_wrappers(callee) {
        Expression::Identifier(ident) => {
            let name = ident.name.as_str();
            !ctx.reassigned.contains(name)
                && ctx.imports.get(name).is_some_and(|import| {
                    is_cloudflare_plugin_specifier(import.source.as_str())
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

pub(super) fn is_external_package_ident(name: &str, ctx: &Ctx<'_, '_>) -> bool {
    !ctx.reassigned.contains(name)
        && ctx
            .imports
            .get(name)
            .is_some_and(|import| !is_local_import_source(import.source.as_str(), ctx))
}

pub(super) fn is_external_package_call(callee: &Expression<'_>, ctx: &Ctx<'_, '_>) -> bool {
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
                        && !is_local_import_source(import.source.as_str(), ctx)
                        && !is_cloudflare_plugin_specifier(import.source.as_str())
                })
        }
        _ => false,
    }
}
