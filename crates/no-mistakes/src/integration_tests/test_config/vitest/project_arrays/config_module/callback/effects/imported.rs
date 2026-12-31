//! A local helper can change an argument even when its return value is unused.
use super::super::super::{exports, objects, shared, Ctx, Options};
use super::fields;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::runner_config::{read_request_source, with_program};
use oxc_ast::ast::{
    AssignmentOperator, AssignmentTarget, BindingPattern, CallExpression, Expression,
    ObjectExpression,
};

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
    let value = argument(call.arguments.first()?.as_expression()?, ctx)?;
    if array(value, ctx).is_none() && objects::expression_object(value, &ctx.bindings).is_none() {
        return None;
    }
    let read = || {
        let path = ctx.resolver.resolve(&import.source, ctx.path)?;
        let source = read_request_source(&path).ok()?;
        with_program(&path, &source, |program, source| {
            let (params, body) = function::exported(program, &import.imported)?;
            let BindingPattern::BindingIdentifier(param) = &params.items.first()?.pattern else {
                return None;
            };
            if params.items.len() != 1 || call.arguments.len() != 1 {
                return None;
            }
            if function::reads_only(body, param.name.as_str()) {
                return Some(Effect::Read);
            }
            analyze(body, param.name.as_str(), value, source, ctx)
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
    let (root, path, replace, values) = match unwrap_ts_wrappers(expr) {
        Expression::CallExpression(call) => {
            let Expression::StaticMemberExpression(method) = &call.callee else {
                return None;
            };
            if method.property.name != "push" {
                return None;
            }
            let (root, path) = fields::member_path(method)?;
            let values = call
                .arguments
                .iter()
                .map(|arg| shared::optional_string(arg.as_expression()?, source))
                .collect::<Option<Vec<_>>>()?;
            (root, path, false, values)
        }
        Expression::AssignmentExpression(assign)
            if assign.operator == AssignmentOperator::Assign =>
        {
            if let AssignmentTarget::ComputedMemberExpression(member) = &assign.left {
                let Expression::NumericLiteral(index) = &member.expression else {
                    return None;
                };
                if !member.object.is_specific_id(param) || index.value.fract() != 0.0 {
                    return None;
                }
                return Some(Effect::Write(Write {
                    target: array(argument, ctx)?,
                    change: Change::Set(
                        index.value as usize,
                        shared::optional_string(&assign.right, source)?,
                    ),
                }));
            }
            let AssignmentTarget::StaticMemberExpression(member) = &assign.left else {
                return None;
            };
            let (root, path) = fields::member_path(member)?;
            let Expression::ArrayExpression(list) = unwrap_ts_wrappers(&assign.right) else {
                return None;
            };
            let values = list
                .elements
                .iter()
                .map(|item| shared::optional_string(item.as_expression()?, source))
                .collect::<Option<Vec<_>>>()?;
            (root, path, true, values)
        }
        _ => return None,
    };
    if root != param {
        return None;
    }
    let mut value = argument;
    let mut fields = path.as_slice();
    if let ["test", rest @ ..] = fields {
        let config = objects::expression_object(value, &ctx.bindings)?;
        value = shared::property_expression_deep(config, "test", &ctx.bindings)?;
        fields = rest;
    }
    let target = match fields {
        ["include"] if replace => objects::expression_object(value, &ctx.bindings)?.span.start,
        ["include", "push"] => {
            let object = objects::expression_object(value, &ctx.bindings)?;
            array(
                shared::property_expression_deep(object, "include", &ctx.bindings)?,
                ctx,
            )?
        }
        ["push"] => array(value, ctx)?,
        _ => return None,
    };
    Some(Effect::Write(Write {
        target,
        change: if replace {
            Change::Replace(values)
        } else {
            Change::Push(values)
        },
    }))
}
