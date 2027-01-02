use super::collect::collect_aliases;
use super::scope::Scope;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::types::ModuleNameMapping;
use oxc_ast::ast::{BindingPattern, CallExpression, Expression, FormalParameters};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

pub(super) fn collect_map_call<'a>(
    call: &'a CallExpression<'a>,
    scope: &Scope<'a, '_, '_>,
    depth: usize,
    env: &BTreeMap<String, String>,
    visited: &mut BTreeSet<(PathBuf, String)>,
    out: &mut Vec<ModuleNameMapping>,
) -> bool {
    let Some((items, param, params, body_expr)) = extract_map_call(call, scope) else {
        return false;
    };
    let child_scope = scope.child_from_params(params);
    for value in items {
        let mut inner = env.clone();
        inner.insert(param.to_owned(), value);
        collect_aliases(body_expr, &child_scope, depth + 1, &inner, visited, out);
    }
    true
}

fn extract_map_call<'a>(
    call: &'a CallExpression<'a>,
    scope: &Scope<'a, '_, '_>,
) -> Option<(
    Vec<String>,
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
    let Expression::ArrayExpression(list) = scope.resolve_expr(&member.object) else {
        return None;
    };
    let items: Vec<String> = list
        .elements
        .iter()
        .map(|el| {
            let Expression::StringLiteral(s) = scope.resolve_expr(el.as_expression()?) else {
                return None;
            };
            Some(crate::ast::js_literal(s).into_owned())
        })
        .collect::<Option<_>>()?;
    (!items.is_empty()).then_some((
        items,
        param.name.as_str(),
        &arrow.params,
        arrow.body.as_expression()?,
    ))
}
