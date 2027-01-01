use super::{config_root, shared};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::shared_project_arrays::Context as Ctx;
use oxc_ast::ast::{BindingPattern, CallExpression, Expression, TemplateLiteral};
use std::collections::BTreeMap;
use std::path::PathBuf;

pub(super) fn resolve_target(
    expr: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
    env: &BTreeMap<String, String>,
) -> Option<PathBuf> {
    let value = unwrap_ts_wrappers(shared::expression_value(expr, &ctx.bindings));
    if let Ok(Some(path)) = config_root(value, ctx) {
        return Some(path);
    }
    let Expression::CallExpression(call) = value else {
        return None;
    };
    if let Some(target) = file_url_with_env(call, ctx, env) {
        return Some(target);
    }
    let Expression::Identifier(callee) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    let arg_val = eval_string(call.arguments.first()?.as_expression()?, ctx, env)?;
    let helper = ctx.bindings.get(callee.name.as_str())?;
    let Expression::ArrowFunctionExpression(arrow) = unwrap_ts_wrappers(helper) else {
        return None;
    };
    let BindingPattern::BindingIdentifier(param_id) = &arrow.params.items.first()?.pattern else {
        return None;
    };
    let body_expr = arrow.body.as_expression()?;
    let mut inner_env = env.clone();
    inner_env.insert(param_id.name.to_string(), arg_val);
    resolve_target(body_expr, ctx, &inner_env)
}

fn file_url_with_env(
    call: &CallExpression<'_>,
    ctx: &Ctx<'_, '_>,
    env: &BTreeMap<String, String>,
) -> Option<PathBuf> {
    let Expression::Identifier(callee) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    let binding = ctx.imports.get(callee.name.as_str())?;
    if !matches!(binding.source.as_str(), "url" | "node:url") || binding.imported != "fileURLToPath"
    {
        return None;
    }
    let Expression::NewExpression(new) =
        unwrap_ts_wrappers(call.arguments.first()?.as_expression()?)
    else {
        return None;
    };
    let [target, base] = new.arguments.as_slice() else {
        return None;
    };
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(base.as_expression()?)
    else {
        return None;
    };
    if member.property.name != "url" || !matches!(member.object, Expression::ImportMeta(_)) {
        return None;
    }
    let rel = eval_string(target.as_expression()?, ctx, env)?;
    if rel.contains([':', '?', '#', '%', '\\']) || rel.starts_with("//") {
        return None;
    }
    Some(normalize_path(&ctx.path.parent()?.join(rel)))
}

fn eval_string(
    expr: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
    env: &BTreeMap<String, String>,
) -> Option<String> {
    match unwrap_ts_wrappers(shared::expression_value(expr, &ctx.bindings)) {
        Expression::Identifier(id) => env.get(id.name.as_str()).cloned(),
        Expression::StringLiteral(s) => Some(crate::ast::js_literal(s).into_owned()),
        Expression::TemplateLiteral(template) => substitute_template(template, env),
        _ => None,
    }
}

pub(super) fn substitute_template(
    template: &TemplateLiteral<'_>,
    env: &BTreeMap<String, String>,
) -> Option<String> {
    let mut out = String::new();
    for (idx, quasi) in template.quasis.iter().enumerate() {
        out.push_str(&no_mistakes_ts_facts::ast::template_quasi_text(quasi));
        if let Some(expr) = template.expressions.get(idx) {
            let Expression::Identifier(id) = unwrap_ts_wrappers(expr) else {
                return None;
            };
            out.push_str(env.get(id.name.as_str())?);
        }
    }
    Some(out)
}
