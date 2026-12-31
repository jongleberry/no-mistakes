//! A local helper can change an argument even when its return value is unused.
use super::super::super::super::imports::{import_bindings, ImportBinding};
use super::super::super::{exports, objects, shared, Ctx, Options};
use super::{constants, fields};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::runner_config::{read_request_source, with_program};
use oxc_ast::ast::{ArrayExpression, BindingPattern, CallExpression, Expression, ObjectExpression};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

mod function;
mod reads;
mod write;
use write::Change;
pub(in super::super) use write::Write;

pub(in super::super) fn array(value: &Expression<'_>, ctx: &Ctx<'_, '_>) -> Option<u32> {
    array_literal(value, ctx).map(|list| list.span.start)
}

fn array_literal<'a>(
    value: &'a Expression<'a>,
    ctx: &Ctx<'a, '_>,
) -> Option<&'a ArrayExpression<'a>> {
    let mut value = unwrap_ts_wrappers(value);
    for _ in 0..=ctx.bindings.len() {
        match value {
            Expression::Identifier(id) => {
                value = unwrap_ts_wrappers(ctx.bindings.get(id.name.as_str())?);
            }
            Expression::ArrayExpression(list) => return Some(list),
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
    let mut other_unsafe = false;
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
        if let Some(value) = bound.filter(|value| {
            array(value, ctx).is_some()
                || objects::expression_object(value, &ctx.bindings).is_some()
        }) {
            if candidate.is_some() {
                return Some(Effect::Unknown);
            }
            candidate = Some((index, value));
            continue;
        }
        if !constants::is_pure_argument(expr, ctx) {
            other_unsafe = true;
        }
    }
    let (index, value) = candidate?;
    if other_unsafe {
        return Some(Effect::Unknown);
    }
    Some(
        inspect_export(import, ctx.path, &mut BTreeSet::new(), index, value, ctx)
            .unwrap_or(Effect::Unknown),
    )
}

fn inspect_export(
    import: &ImportBinding,
    from: &Path,
    seen: &mut BTreeSet<(PathBuf, String)>,
    index: usize,
    value: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
) -> Option<Effect> {
    if !import.source.starts_with('.') {
        return None;
    }
    let path = ctx.resolver.resolve(&import.source, from)?;
    if !seen.insert((path.clone(), import.imported.clone())) {
        return None;
    }
    let source = read_request_source(&path).ok()?;
    with_program(&path, &source, |program, source| {
        let (params, body) = match function::resolve(program, &import.imported)? {
            function::Resolved::Reexport(next) => {
                return inspect_export(&next, &path, seen, index, value, ctx);
            }
            function::Resolved::Function(params, body) => (params, body),
        };
        // Defaults and binding patterns can run code before the body.
        if params.rest.is_some()
            || params.items.iter().any(|item| {
                item.initializer.is_some()
                    || !matches!(item.pattern, BindingPattern::BindingIdentifier(_))
            })
        {
            return None;
        }
        let BindingPattern::BindingIdentifier(param) = &params.items.get(index)?.pattern else {
            return None;
        };
        let list = array_literal(value, ctx);
        let scalar = |field: &str| {
            if field == "length" && list.is_some() {
                return true;
            }
            objects::expression_object(value, &ctx.bindings)
                .and_then(|obj| shared::property_expression_deep(obj, field, &ctx.bindings))
                .is_some_and(reads::primitive)
        };
        if reads::reads_only(body, param.name.as_str(), list, scalar) {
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
