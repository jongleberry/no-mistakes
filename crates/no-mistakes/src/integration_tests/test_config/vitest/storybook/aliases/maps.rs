use super::super::super::mappings::uncovered_mapping;
use super::collect::collect_aliases;
use super::scope::{Resolved, Scope};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::jest::mapper::slash_path;
use crate::integration_tests::types::ModuleNameMapping;
use oxc_ast::ast::{BindingPattern, CallExpression, Expression, FormalParameters};
use std::collections::BTreeSet;
use std::path::PathBuf;

pub(super) fn collect_map_call<'a>(
    call: &'a CallExpression<'a>,
    scope: &Scope<'a, '_, '_>,
    depth: usize,
    visited: &mut BTreeSet<(PathBuf, String)>,
    out: &mut Vec<ModuleNameMapping>,
) -> bool {
    let Some((receiver, param, params, body_expr)) = extract_map_call(call) else {
        return false;
    };
    if let Some(items) = extract_string_items(receiver, scope) {
        for value in items {
            let child_scope = scope.child_with_literal(params, param, value);
            collect_aliases(body_expr, &child_scope, depth + 1, visited, out);
        }
    } else {
        let mut partial = Vec::new();
        let child_scope = scope.child_from_params(params);
        collect_aliases(body_expr, &child_scope, depth + 1, visited, &mut partial);
        for entry in partial {
            if let Some(alias) = entry.alias {
                let uncovered = uncovered_mapping(slash_path(&alias.target));
                if !out.contains(&uncovered) {
                    out.push(uncovered);
                }
            }
        }
    }
    true
}

fn extract_map_call<'a>(
    call: &'a CallExpression<'a>,
) -> Option<(
    &'a Expression<'a>,
    &'a str,
    &'a FormalParameters<'a>,
    &'a Expression<'a>,
)> {
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    (member.property.name == "map").then_some(())?;
    let Expression::ArrowFunctionExpression(arrow) =
        unwrap_ts_wrappers(call.arguments.first()?.as_expression()?)
    else {
        return None;
    };
    let BindingPattern::BindingIdentifier(param) = &arrow.params.items.first()?.pattern else {
        return None;
    };
    Some((
        &member.object,
        param.name.as_str(),
        &arrow.params,
        arrow.body.as_expression()?,
    ))
}

fn extract_string_items<'a>(
    receiver: &'a Expression<'a>,
    scope: &Scope<'a, '_, '_>,
) -> Option<Vec<String>> {
    let Resolved::Expr(Expression::ArrayExpression(list), list_scope) =
        scope.resolve_expr_in_scope(receiver)
    else {
        return None;
    };
    let items: Vec<String> = list
        .elements
        .iter()
        .map(
            |el| match list_scope.resolve_expr_in_scope(el.as_expression()?) {
                Resolved::Literal(value) => Some(value),
                Resolved::Expr(Expression::StringLiteral(s), _) => {
                    Some(crate::ast::js_literal(s.as_ref()).into_owned())
                }
                _ => None,
            },
        )
        .collect::<Option<_>>()?;
    (!items.is_empty()).then_some(items)
}
