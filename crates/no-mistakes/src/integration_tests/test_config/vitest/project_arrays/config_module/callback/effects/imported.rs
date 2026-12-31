//! A local helper can change an argument even when its return value is unused.
use super::super::super::{exports, objects, shared, Ctx, Options};
use super::fields;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::runner_config::{read_request_source, with_program};
use oxc_ast::ast::{BindingPattern, CallExpression, Expression, ObjectExpression};

mod function;
mod write;
use write::Change;
pub(in super::super) use write::Write;

fn array(value: &Expression<'_>, ctx: &Ctx<'_, '_>) -> Option<u32> {
    let mut value = unwrap_ts_wrappers(value);
    for _ in 0..=ctx.bindings.len() {
        match value {
            Expression::Identifier(id) => {
                value = unwrap_ts_wrappers(ctx.bindings.get(id.name.as_str())?);
            }
            Expression::ArrayExpression(list) => return Some(list.span.start),
            _ => break,
        }
    }
    None
}

pub(super) enum Effect {
    Read,
    Unknown,
    Write(Write),
}

fn argument<'a>(arg: &Expression<'_>, ctx: &Ctx<'a, '_>) -> Option<&'a Expression<'a>> {
    match unwrap_ts_wrappers(arg) {
        Expression::Identifier(id) => ctx.bindings.get(id.name.as_str()).copied(),
        Expression::StaticMemberExpression(member) => {
            let (root, fields) = fields::member_path(member)?;
            let mut value = *ctx.bindings.get(root)?;
            for field in fields {
                let object = objects::expression_object(value, &ctx.bindings)?;
                value = shared::property_expression_deep(object, field, &ctx.bindings)?;
            }
            Some(value)
        }
        _ => None,
    }
}

pub(super) fn inspect(call: &CallExpression<'_>, ctx: &Ctx<'_, '_>) -> Option<Effect> {
    let Expression::Identifier(id) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    let import = ctx.imports.get(id.name.as_str())?;
    if !import.source.starts_with('.') || call.arguments.is_empty() {
        return None;
    }
    let mut candidate = None;
    for (index, arg) in call.arguments.iter().enumerate() {
        let Some(expr) = arg.as_expression() else {
            // Spreads shift parameter positions.
            return Some(Effect::Unknown);
        };
        let bound = argument(expr, ctx);
        // A conditional argument can expose either list, even in an initializer.
        if matches!(
            unwrap_ts_wrappers(bound.unwrap_or(expr)),
            Expression::ConditionalExpression(_)
        ) {
            return Some(Effect::Unknown);
        }
        let Some(value) = bound else { continue };
        if array(value, ctx).is_some() || objects::expression_object(value, &ctx.bindings).is_some()
        {
            if candidate.is_some() {
                return Some(Effect::Unknown);
            }
            candidate = Some((index, value));
        }
    }
    let (index, value) = candidate?;
    let read = || {
        let path = ctx.resolver.resolve(&import.source, ctx.path)?;
        let source = read_request_source(&path).ok()?;
        with_program(&path, &source, |program, source| {
            let (params, body) = function::exported(program, &import.imported)?;
            let BindingPattern::BindingIdentifier(param) = &params.items.get(index)?.pattern else {
                return None;
            };
            let scalar = |field: &str| {
                if field == "length" && array(value, ctx).is_some() {
                    return true;
                }
                objects::expression_object(value, &ctx.bindings)
                    .and_then(|obj| shared::property_expression_deep(obj, field, &ctx.bindings))
                    .is_some_and(Expression::is_literal)
            };
            if function::reads_only(
                body,
                param.name.as_str(),
                array(value, ctx).is_some(),
                scalar,
            ) {
                return Some(Effect::Read);
            }
            analyze(
                function::single(body)?,
                param.name.as_str(),
                value,
                source,
                ctx,
            )
        })
        .ok()?
    };
    Some(read().unwrap_or(Effect::Unknown))
}

fn analyze(
    expr: &Expression<'_>,
    param: &str,
    argument: &Expression<'_>,
    source: &str,
    ctx: &Ctx<'_, '_>,
) -> Option<Effect> {
    let (path, change) = write::operation(unwrap_ts_wrappers(expr), param, source)?;
    let mut value = argument;
    let mut fields = path.as_slice();
    if let ["test", rest @ ..] = fields {
        let config = objects::expression_object(value, &ctx.bindings)?;
        value = shared::property_expression_deep(config, "test", &ctx.bindings)?;
        fields = rest;
    }
    let target = match (&change, fields) {
        (Change::Replace(_), ["include"]) => {
            objects::expression_object(value, &ctx.bindings)?.span.start
        }
        (Change::Push(_), ["include", "push"]) => {
            let object = objects::expression_object(value, &ctx.bindings)?;
            array(
                shared::property_expression_deep(object, "include", &ctx.bindings)?,
                ctx,
            )?
        }
        (Change::Push(_), ["push"]) | (Change::Set(..), []) => array(value, ctx)?,
        _ => return None,
    };
    Some(Effect::Write(Write { target, change }))
}
