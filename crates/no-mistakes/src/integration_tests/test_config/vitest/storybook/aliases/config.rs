use super::collect::collect_aliases;
use super::scope::{Resolved, Scope};
use super::MAX_DEPTH;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::types::ModuleNameMapping;
use oxc_ast::ast::{Argument, AssignmentTarget, Expression, ObjectExpression, ObjectPropertyKind};
use std::collections::BTreeSet;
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
    match scope.resolve_expr_in_scope(expr) {
        Resolved::Expr(Expression::ObjectExpression(config), resolved_scope) => {
            visit_resolve_object(config, &resolved_scope, visited, out);
        }
        Resolved::Expr(Expression::CallExpression(call), resolved_scope)
            if is_merge_config(&call.callee, &resolved_scope) =>
        {
            for arg in call.arguments.iter().rev() {
                if let Some(arg_expr) = arg.as_expression() {
                    visit_returned_config(arg_expr, &resolved_scope, depth + 1, visited, out);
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
                if member.property.name == "alias" && is_resolve_member(&member.object, scope, 0) {
                    collect_aliases(&assign.right, scope, 0, visited, out);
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
    if alias_member.property.name != "alias" || !is_resolve_member(&alias_member.object, scope, 0) {
        return;
    }
    for arg in &call.arguments {
        let expr = match arg {
            Argument::SpreadElement(spread) => Some(&spread.argument),
            _ => arg.as_expression(),
        };
        if let Some(expr) = expr {
            collect_aliases(expr, scope, 0, visited, out);
        }
    }
}

fn visit_resolve_object<'a>(
    config: &'a ObjectExpression<'a>,
    scope: &Scope<'a, '_, '_>,
    visited: &mut BTreeSet<(PathBuf, String)>,
    out: &mut Vec<ModuleNameMapping>,
) {
    let Some((Expression::ObjectExpression(resolve), resolve_scope)) =
        scope.property(config, "resolve")
    else {
        return;
    };
    if let Some((alias, alias_scope)) = resolve_scope.property(resolve, "alias") {
        collect_aliases(alias, &alias_scope, 0, visited, out);
    }
}

fn is_vite_import_source(source: &str) -> bool {
    matches!(source, "vite" | "vitest/config")
}

fn is_merge_config(callee: &Expression<'_>, scope: &Scope<'_, '_, '_>) -> bool {
    let unshadowed = |name: &str| {
        !scope.is_local(name)
            && !scope.ctx.bindings.contains_key(name)
            && !scope.ctx.functions.contains_key(name)
    };
    match unwrap_ts_wrappers(callee) {
        Expression::Identifier(id) if unshadowed(id.name.as_str()) => scope
            .ctx
            .imports
            .get(id.name.as_str())
            .is_some_and(|b| b.imported == "mergeConfig" && is_vite_import_source(&b.source)),
        Expression::StaticMemberExpression(member) if member.property.name == "mergeConfig" => {
            matches!(unwrap_ts_wrappers(&member.object), Expression::Identifier(ns)
                if unshadowed(ns.name.as_str())
                    && scope.ctx.imports.get(ns.name.as_str())
                        .is_some_and(|b| b.imported == "*" && is_vite_import_source(&b.source)))
        }
        _ => false,
    }
}

fn is_resolve_member(expr: &Expression<'_>, scope: &Scope<'_, '_, '_>, depth: usize) -> bool {
    if depth >= MAX_DEPTH {
        return false;
    }
    match unwrap_ts_wrappers(expr) {
        Expression::StaticMemberExpression(owner) if owner.property.name == "resolve" => {
            is_config_expr(&owner.object, scope, depth + 1)
        }
        Expression::Identifier(id) => match scope.lookup_ident(id.name.as_str()) {
            Some(Resolved::Expr(init, init_scope)) => {
                is_resolve_member(init, &init_scope, depth + 1)
            }
            _ => false,
        },
        _ => false,
    }
}

fn is_config_expr(expr: &Expression<'_>, scope: &Scope<'_, '_, '_>, depth: usize) -> bool {
    if depth >= MAX_DEPTH {
        return false;
    }
    match unwrap_ts_wrappers(expr) {
        Expression::Identifier(id) => {
            if scope.is_config_param(id.name.as_str()) {
                return true;
            }
            match scope.lookup_ident(id.name.as_str()) {
                Some(Resolved::Expr(init, init_scope)) => {
                    is_config_expr(init, &init_scope, depth + 1)
                }
                _ => false,
            }
        }
        Expression::ObjectExpression(object) => object.properties.iter().any(|prop| {
            matches!(prop, ObjectPropertyKind::SpreadProperty(spread)
                if is_config_expr(&spread.argument, scope, depth + 1))
        }),
        _ => false,
    }
}
