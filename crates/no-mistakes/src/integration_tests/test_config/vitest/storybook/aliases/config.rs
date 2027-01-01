use super::collect::{collect_aliases, with_imported_module};
use super::{shared, Ctx, MAX_DEPTH};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::types::ModuleNameMapping;
use oxc_ast::ast::{Expression, ObjectPropertyKind};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

pub(super) fn visit_returned_config(
    expr: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
    depth: usize,
    visited: &mut BTreeSet<(PathBuf, String)>,
    out: &mut Vec<ModuleNameMapping>,
) {
    if depth >= MAX_DEPTH {
        return;
    }
    let value = unwrap_ts_wrappers(shared::expression_value(expr, &ctx.bindings));
    match value {
        Expression::ObjectExpression(config) => {
            if let Some(resolve) =
                shared::property_expression_deep(config, "resolve", &ctx.bindings)
            {
                if let Expression::ObjectExpression(resolve) =
                    unwrap_ts_wrappers(shared::expression_value(resolve, &ctx.bindings))
                {
                    if let Some(alias) =
                        shared::property_expression_deep(resolve, "alias", &ctx.bindings)
                    {
                        collect_aliases(alias, ctx, 0, &BTreeMap::new(), visited, out);
                    }
                }
            }
            for property in config.properties.iter().rev() {
                if let ObjectPropertyKind::SpreadProperty(spread) = property {
                    visit_returned_config(&spread.argument, ctx, depth + 1, visited, out);
                }
            }
        }
        Expression::CallExpression(call) if is_config_merge_call(&call.callee, ctx) => {
            for arg in call.arguments.iter().rev() {
                if let Some(arg_expr) = arg.as_expression() {
                    visit_returned_config(arg_expr, ctx, depth + 1, visited, out);
                }
            }
        }
        Expression::Identifier(id) => {
            with_imported_module(
                id.name.as_str(),
                ctx,
                visited,
                |imported, local, visited| {
                    if let Some(value) = local.bindings.get(imported) {
                        visit_returned_config(value, local, depth + 1, visited, out);
                    }
                },
            );
        }
        _ => {}
    }
}

fn is_config_merge_call(callee: &Expression<'_>, ctx: &Ctx<'_, '_>) -> bool {
    match unwrap_ts_wrappers(callee) {
        Expression::Identifier(id) => {
            let name = id.name.as_str();
            if name == "mergeConfig" {
                return true;
            }
            ctx.imports
                .get(name)
                .is_some_and(|binding| binding.imported == "mergeConfig")
        }
        Expression::StaticMemberExpression(member) => {
            let prop = member.property.name.as_str();
            if prop == "mergeConfig" {
                return true;
            }
            prop == "assign"
                && matches!(
                    unwrap_ts_wrappers(&member.object),
                    Expression::Identifier(id) if id.name == "Object"
                )
        }
        _ => false,
    }
}
