use super::{collect_aliases, shared};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::shared_project_arrays::Context as Ctx;
use crate::integration_tests::types::ModuleNameMapping;
use oxc_ast::ast::{
    ArrayExpression, ArrayPatternElement, ArrowFunctionExpression, BindingPattern, CallExpression,
    Expression, ObjectPropertyKind,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

pub(super) fn collect_map_call(
    call: &CallExpression<'_>,
    ctx: &Ctx<'_, '_>,
    depth: usize,
    env: &BTreeMap<String, String>,
    visited: &mut BTreeSet<(PathBuf, String)>,
    out: &mut Vec<ModuleNameMapping>,
) -> bool {
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return false;
    };
    if member.property.name != "map" {
        return false;
    }
    let Some(Expression::ArrowFunctionExpression(arrow)) = call
        .arguments
        .first()
        .and_then(|arg| arg.as_expression())
        .map(unwrap_ts_wrappers)
    else {
        return false;
    };
    let Some(body_expr) = arrow_body_expr(arrow) else {
        return false;
    };
    let Some(param) = arrow.params.items.first() else {
        return false;
    };
    let items = map_items(&member.object, ctx);
    if items.is_empty() {
        return false;
    }
    for row in items {
        let mut inner = env.clone();
        bind_row(&param.pattern, &row, &mut inner);
        collect_aliases(body_expr, ctx, depth + 1, &inner, visited, out);
    }
    true
}

fn arrow_body_expr<'a>(arrow: &'a ArrowFunctionExpression<'a>) -> Option<&'a Expression<'a>> {
    arrow.body.as_expression()
}

fn map_items(object: &Expression<'_>, ctx: &Ctx<'_, '_>) -> Vec<Vec<String>> {
    match unwrap_ts_wrappers(shared::expression_value(object, &ctx.bindings)) {
        Expression::ArrayExpression(list) => array_rows(list, ctx),
        Expression::CallExpression(call) => object_entries_rows(call, ctx),
        _ => Vec::new(),
    }
}

fn array_rows(list: &ArrayExpression<'_>, ctx: &Ctx<'_, '_>) -> Vec<Vec<String>> {
    list.elements
        .iter()
        .filter_map(|el| {
            let expr =
                unwrap_ts_wrappers(shared::expression_value(el.as_expression()?, &ctx.bindings));
            match expr {
                Expression::StringLiteral(s) => Some(vec![crate::ast::js_literal(s).into_owned()]),
                Expression::ArrayExpression(tuple) => tuple
                    .elements
                    .iter()
                    .map(|item| {
                        let Expression::StringLiteral(s) = unwrap_ts_wrappers(
                            shared::expression_value(item.as_expression()?, &ctx.bindings),
                        ) else {
                            return None;
                        };
                        Some(crate::ast::js_literal(s).into_owned())
                    })
                    .collect(),
                _ => None,
            }
        })
        .collect()
}

fn object_entries_rows(call: &CallExpression<'_>, ctx: &Ctx<'_, '_>) -> Vec<Vec<String>> {
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return Vec::new();
    };
    if member.property.name != "entries"
        || !matches!(unwrap_ts_wrappers(&member.object), Expression::Identifier(id) if id.name == "Object")
    {
        return Vec::new();
    }
    let Some(arg) = call.arguments.first().and_then(|arg| arg.as_expression()) else {
        return Vec::new();
    };
    let Expression::ObjectExpression(object) =
        unwrap_ts_wrappers(shared::expression_value(arg, &ctx.bindings))
    else {
        return Vec::new();
    };
    object
        .properties
        .iter()
        .filter_map(|prop| {
            let ObjectPropertyKind::ObjectProperty(prop) = prop else {
                return None;
            };
            let key = no_mistakes_ts_facts::ast::property_key_name(&prop.key)?.into_owned();
            let Expression::StringLiteral(val) =
                unwrap_ts_wrappers(shared::expression_value(&prop.value, &ctx.bindings))
            else {
                return None;
            };
            Some(vec![key, crate::ast::js_literal(val).into_owned()])
        })
        .collect()
}

fn bind_row(pattern: &BindingPattern<'_>, row: &[String], env: &mut BTreeMap<String, String>) {
    match pattern {
        BindingPattern::BindingIdentifier(id) => {
            if let Some(val) = row.first() {
                env.insert(id.name.to_string(), val.clone());
            }
        }
        BindingPattern::ArrayPattern(array) => {
            for (item, val) in array.elements.iter().zip(row) {
                if let ArrayPatternElement::BindingIdentifier(id) = item {
                    env.insert(id.name.to_string(), val.clone());
                }
            }
        }
        _ => {}
    }
}
