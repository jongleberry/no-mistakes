use super::collect::collect_aliases;
use super::scope::Scope;
use super::MAX_DEPTH;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::types::ModuleNameMapping;
use oxc_ast::ast::{Argument, AssignmentTarget, Expression, ObjectExpression};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

pub(super) fn visit_returned_config<'a>(
    expr: &'a Expression<'a>,
    scope: &Scope<'a, '_, '_>,
    depth: usize,
    visited: &mut BTreeSet<(PathBuf, String)>,
    out: &mut Vec<ModuleNameMapping>,
) {
    if depth >= MAX_DEPTH {
        return;
    }
    match scope.resolve_expr(expr) {
        Expression::ObjectExpression(config) => visit_resolve_object(config, scope, visited, out),
        Expression::CallExpression(call) if is_merge_config(&call.callee) => {
            for arg in call.arguments.iter().rev() {
                if let Some(arg_expr) = arg.as_expression() {
                    visit_returned_config(arg_expr, scope, depth + 1, visited, out);
                }
            }
        }
        _ => {}
    }
}

pub(super) fn visit_config_statement<'a>(
    expr: &'a Expression<'a>,
    scope: &Scope<'a, '_, '_>,
    visited: &mut BTreeSet<(PathBuf, String)>,
    out: &mut Vec<ModuleNameMapping>,
) {
    match unwrap_ts_wrappers(expr) {
        Expression::AssignmentExpression(assign) => {
            if let AssignmentTarget::StaticMemberExpression(member) = &assign.left {
                if member.property.name == "alias" && is_resolve_member(&member.object) {
                    collect_aliases(&assign.right, scope, 0, &BTreeMap::new(), visited, out);
                }
            }
        }
        Expression::CallExpression(call) => visit_alias_push(call, scope, visited, out),
        _ => {}
    }
}

fn visit_alias_push<'a>(
    call: &'a oxc_ast::ast::CallExpression<'a>,
    scope: &Scope<'a, '_, '_>,
    visited: &mut BTreeSet<(PathBuf, String)>,
    out: &mut Vec<ModuleNameMapping>,
) {
    let Expression::StaticMemberExpression(push_member) = unwrap_ts_wrappers(&call.callee) else {
        return;
    };
    if push_member.property.name != "push" {
        return;
    }
    let Expression::StaticMemberExpression(alias_member) = unwrap_ts_wrappers(&push_member.object)
    else {
        return;
    };
    if alias_member.property.name != "alias" || !is_resolve_member(&alias_member.object) {
        return;
    }
    for arg in &call.arguments {
        let expr = match arg {
            Argument::SpreadElement(spread) => Some(&spread.argument),
            _ => arg.as_expression(),
        };
        if let Some(expr) = expr {
            collect_aliases(expr, scope, 0, &BTreeMap::new(), visited, out);
        }
    }
}

fn visit_resolve_object<'a>(
    config: &'a ObjectExpression<'a>,
    scope: &Scope<'a, '_, '_>,
    visited: &mut BTreeSet<(PathBuf, String)>,
    out: &mut Vec<ModuleNameMapping>,
) {
    let Some(Expression::ObjectExpression(resolve)) = scope.property(config, "resolve") else {
        return;
    };
    if let Some(alias) = scope.property(resolve, "alias") {
        collect_aliases(alias, scope, 0, &BTreeMap::new(), visited, out);
    }
}

fn is_merge_config(callee: &Expression<'_>) -> bool {
    matches!(unwrap_ts_wrappers(callee), Expression::Identifier(id) if id.name == "mergeConfig")
}

fn is_resolve_member(expr: &Expression<'_>) -> bool {
    matches!(unwrap_ts_wrappers(expr), Expression::StaticMemberExpression(owner) if owner.property.name == "resolve")
}
