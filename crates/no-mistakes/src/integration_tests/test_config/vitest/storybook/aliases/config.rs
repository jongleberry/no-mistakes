use super::collect::collect_aliases;
use super::{shared, Ctx, MAX_DEPTH};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::types::ModuleNameMapping;
use oxc_ast::ast::{AssignmentTarget, Expression, ObjectExpression};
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
    match unwrap_ts_wrappers(shared::expression_value(expr, &ctx.bindings)) {
        Expression::ObjectExpression(config) => visit_resolve_object(config, ctx, visited, out),
        Expression::CallExpression(call) if is_merge_config(&call.callee) => {
            for arg in call.arguments.iter().rev() {
                if let Some(arg_expr) = arg.as_expression() {
                    visit_returned_config(arg_expr, ctx, depth + 1, visited, out);
                }
            }
        }
        _ => {}
    }
}

pub(super) fn visit_config_assignment(
    expr: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
    visited: &mut BTreeSet<(PathBuf, String)>,
    out: &mut Vec<ModuleNameMapping>,
) {
    let Expression::AssignmentExpression(assign) = unwrap_ts_wrappers(expr) else {
        return;
    };
    let AssignmentTarget::StaticMemberExpression(member) = &assign.left else {
        return;
    };
    if member.property.name == "alias" && is_resolve_member(&member.object) {
        collect_aliases(&assign.right, ctx, 0, &BTreeMap::new(), visited, out);
    }
}

fn visit_resolve_object(
    config: &ObjectExpression<'_>,
    ctx: &Ctx<'_, '_>,
    visited: &mut BTreeSet<(PathBuf, String)>,
    out: &mut Vec<ModuleNameMapping>,
) {
    let Some(resolve) = shared::property_expression_deep(config, "resolve", &ctx.bindings) else {
        return;
    };
    let Expression::ObjectExpression(resolve) =
        unwrap_ts_wrappers(shared::expression_value(resolve, &ctx.bindings))
    else {
        return;
    };
    if let Some(alias) = shared::property_expression_deep(resolve, "alias", &ctx.bindings) {
        collect_aliases(alias, ctx, 0, &BTreeMap::new(), visited, out);
    }
}

fn is_merge_config(callee: &Expression<'_>) -> bool {
    matches!(unwrap_ts_wrappers(callee), Expression::Identifier(id) if id.name == "mergeConfig")
}

fn is_resolve_member(expr: &Expression<'_>) -> bool {
    matches!(unwrap_ts_wrappers(expr), Expression::StaticMemberExpression(owner) if owner.property.name == "resolve")
}
