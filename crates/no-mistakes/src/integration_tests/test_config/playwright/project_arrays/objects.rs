use super::root_spreads::conditional::{effect, Effect};
use super::{shared, Ctx, ExprMap, Options};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::deadlines;
use crate::integration_tests::types::DeadlineUnknownReason;
use anyhow::Result;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};
use oxc_span::GetSpan;
use std::collections::BTreeSet;

use crate::integration_tests::test_config::shared_project_arrays::object_calls::{
    self as calls, ObjectCallOps,
};
mod exports;
mod methods;
mod properties;
pub(super) use exports::imported_object_options;
use methods::apply_method_property;
use properties::{merge_options, merge_property, obscure_by_spread, obscure_selection};

fn object_call_ops() -> ObjectCallOps<Options> {
    ObjectCallOps {
        expression_object_options,
        import_bindings: super::import_bindings,
        mark_uncertain: None,
        exclude_written_objects: true,
    }
}

pub(super) fn project_object_options(
    object: &ObjectExpression<'_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Options> {
    let mut options = Options::default();
    for property in &object.properties {
        match property {
            ObjectPropertyKind::ObjectProperty(property) => {
                let name = crate::ast::property_key_name(&property.key);
                if property.key.is_computed() && name.is_none() {
                    obscure_selection(&mut options, ctx, property.span());
                    deadlines::obscure(
                        &mut options.deadlines,
                        ctx.path,
                        property.span(),
                        DeadlineUnknownReason::ComputedProperty,
                        false,
                    );
                    continue;
                }
                merge_property(
                    &mut options,
                    name.as_deref(),
                    &property.value,
                    property.span().start,
                    ctx,
                )?;
            }
            ObjectPropertyKind::MethodProperty(property) => {
                apply_method_property(
                    &property.key,
                    property.span(),
                    property.kind,
                    &mut options,
                    ctx,
                );
            }
            ObjectPropertyKind::SpreadProperty(spread) => {
                if let Some(imported) = spread_options(&spread.argument, ctx)? {
                    merge_options(&mut options, imported);
                } else {
                    match effect(&spread.argument, ctx) {
                        Effect::Unchanged => {}
                        Effect::Dependencies => options.dependencies = Some(vec![None]),
                        Effect::Opaque => obscure_by_spread(&mut options, ctx, spread),
                    }
                    deadlines::obscure(
                        &mut options.deadlines,
                        ctx.path,
                        spread.span(),
                        DeadlineUnknownReason::OpaqueSpread,
                        false,
                    );
                }
            }
        }
    }
    Ok(options)
}

fn spread_options(expression: &Expression<'_>, ctx: &mut Ctx<'_, '_>) -> Result<Option<Options>> {
    expression_object_options(expression, ctx)
}

pub(super) fn expression_object_options(
    expression: &Expression<'_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Option<Options>> {
    let mut result = expression_object_options_inner(expression, ctx)?;
    if !matches!(
        unwrap_ts_wrappers(expression),
        Expression::ObjectExpression(_)
    ) {
        if let Some(options) = &mut result {
            options.declaration_unproven |= !plain_reference(expression, ctx);
            deadlines::unproved_case(&mut options.deadlines, ctx.path, expression.span());
        }
    }
    Ok(result)
}

fn plain_reference(expression: &Expression<'_>, ctx: &Ctx<'_, '_>) -> bool {
    match unwrap_ts_wrappers(expression) {
        Expression::Identifier(id) if ctx.imports.contains_key(id.name.as_str()) => {
            ctx.functions.single_use_import(id.name.as_str())
        }
        Expression::Identifier(_) => {
            // A write anywhere in the chain invalidates the initializer.
            let mut seen = ctx.reassigned.clone();
            shared::plain_config_object(expression, &ctx.bindings, &mut seen).is_some()
        }
        Expression::StaticMemberExpression(member) => {
            matches!(&member.object, Expression::Identifier(id)
                if ctx.functions.single_use_import(id.name.as_str())
                    && ctx.imports.get(id.name.as_str()).is_some_and(|i| i.imported == "*"))
        }
        _ => false,
    }
}

fn expression_object_options_inner(
    expression: &Expression<'_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Option<Options>> {
    match unwrap_ts_wrappers(expression) {
        Expression::Identifier(identifier) => {
            let name = identifier.name.as_str();
            if let Some(expression) = ctx.bindings.get(name).copied() {
                return ctx.with_binding_scope(name, expression, |scope_ctx| {
                    let Some(object) = expression_object(expression, &scope_ctx.bindings) else {
                        return Ok(None);
                    };
                    let key = format!("object:{}:{}", object.span.start, object.span.end);
                    if !scope_ctx.object_seen.insert(key.clone()) {
                        return Ok(None);
                    }
                    let mut result = project_object_options(object, scope_ctx).map(Some);
                    scope_ctx.object_seen.remove(&key);
                    if scope_ctx.reassigned.contains(name) {
                        if let Ok(Some(options)) = &mut result {
                            options.name_unresolved = true;
                        }
                    }
                    result
                });
            }
            if let Some(import) = ctx.imports.get(name).cloned() {
                return imported_object_options(&import, ctx);
            }
            return Ok(None);
        }
        Expression::StaticMemberExpression(member) => {
            return super::root_spreads::namespace_member_project_options(member, ctx);
        }
        Expression::CallExpression(call) if call.arguments.is_empty() => {
            return calls::call_object_options(&call.callee, ctx, &object_call_ops());
        }
        Expression::CallExpression(_) => return Ok(None),
        _ => {}
    }
    let Some(object) = expression_object(expression, &ctx.bindings) else {
        return Ok(None);
    };
    project_object_options(object, ctx).map(Some)
}

pub(super) fn expression_object<'a>(
    expression: &'a Expression<'a>,
    bindings: &ExprMap<'a>,
) -> Option<&'a ObjectExpression<'a>> {
    let mut seen = BTreeSet::new();
    shared::expression_config_object(expression, bindings, &mut seen)
}
