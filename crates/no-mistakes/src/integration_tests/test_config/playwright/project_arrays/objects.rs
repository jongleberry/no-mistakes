use super::{shared, Ctx, ExprMap, Options};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::deadlines;
use crate::integration_tests::types::DeadlineUnknownReason;
use anyhow::Result;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectMethodKind, ObjectPropertyKind};
use oxc_span::GetSpan;
use std::collections::BTreeSet;

use crate::integration_tests::test_config::shared_project_arrays::object_calls::{
    self as calls, ObjectCallOps,
};
mod exports;
mod properties;
pub(super) use exports::imported_object_options;
use properties::{merge_options, merge_property, obscure_selection};

fn object_call_ops() -> ObjectCallOps<Options> {
    ObjectCallOps {
        expression_object_options,
        import_bindings: super::import_bindings,
        mark_uncertain: None,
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
                let warning = |key| {
                    Some(super::super::Patterns::opaque_spread(
                        property.span(),
                        ctx.source,
                        ctx.path,
                        key,
                    ))
                };
                match crate::ast::property_key_name(&property.key).as_deref() {
                    Some("testMatch") => options.test_match = warning("testMatch"),
                    Some("testIgnore") => options.test_ignore = warning("testIgnore"),
                    Some("testDir") => {
                        options.directory_unknown = false;
                        options.test_dir = None;
                        options.directory_error = None;
                        options.directory_accessor = Some(ctx.path.to_owned());
                    }
                    Some("use") => {
                        options.browser_use = Some((
                            super::super::BrowserSetting::unknown(),
                            super::super::BrowserSetting::unknown(),
                        ));
                    }
                    Some("baseURL") => {
                        options.base_url = Some(super::super::BrowserSetting::unknown());
                    }
                    Some("testIdAttribute") => {
                        options.test_id_attribute = Some(super::super::BrowserSetting::unknown());
                    }
                    None if property.key.is_computed() => {
                        obscure_selection(&mut options, ctx, property.span())
                    }
                    _ => {}
                }
                if property.kind != ObjectMethodKind::Method
                    && crate::ast::property_key_name(&property.key).as_deref() == Some("timeout")
                {
                    options.deadlines.case = Some(deadlines::unknown(
                        DeadlineUnknownReason::Accessor,
                        ctx.path,
                        Some(property.span()),
                    ));
                }
            }
            ObjectPropertyKind::SpreadProperty(spread) => {
                if let Some(imported) = spread_options(&spread.argument, ctx)? {
                    merge_options(&mut options, imported);
                } else {
                    if !super::root_spreads::conditional::preserves_selection(&spread.argument, ctx)
                    {
                        obscure_selection(&mut options, ctx, spread.span());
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
            deadlines::unproved_case(&mut options.deadlines, ctx.path, expression.span());
        }
    }
    Ok(result)
}

fn expression_object_options_inner(
    expression: &Expression<'_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Option<Options>> {
    match unwrap_ts_wrappers(expression) {
        Expression::Identifier(identifier) => {
            let name = identifier.name.as_str();
            if let Some(import) = ctx.imports.get(name).cloned() {
                return imported_object_options(&import, ctx);
            }
            if !ctx.object_seen.insert(name.to_string()) {
                return Ok(None);
            }
            let result = match ctx
                .bindings
                .get(name)
                .and_then(|expression| expression_object(expression, &ctx.bindings))
            {
                Some(object) => project_object_options(object, ctx).map(Some),
                None => Ok(None),
            };
            ctx.object_seen.remove(name);
            return result;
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
