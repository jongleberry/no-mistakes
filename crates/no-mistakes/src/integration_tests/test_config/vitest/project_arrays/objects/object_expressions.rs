use super::super::ImportBinding;
use super::{expression_object, members, pattern_arrays, project_options, Ctx, Options};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::deadlines;
use crate::integration_tests::test_config::shared_project_arrays::static_initializer::source::object_expr_has_getter;
use crate::integration_tests::types::{DeadlineUnknownReason, DeadlineValue};
use anyhow::Result;
use oxc_ast::ast::Expression;
use oxc_span::{GetSpan, Span};

mod imports;
pub(super) use imports::imported_binding;
use imports::imported_options_from;

pub(super) fn spread_options(
    expression: &Expression<'_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Option<Options>> {
    expression_object_options_with_spread(expression, ctx, true)
}

pub(in crate::integration_tests::test_config::vitest::project_arrays) fn expression_object_options(
    expression: &Expression<'_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Option<Options>> {
    expression_object_options_with_spread(expression, ctx, false)
}

fn expression_object_options_with_spread(
    expression: &Expression<'_>,
    ctx: &mut Ctx<'_, '_>,
    from_spread: bool,
) -> Result<Option<Options>> {
    let mut result = expression_object_options_inner(expression, ctx, from_spread)?;
    if !matches!(
        unwrap_ts_wrappers(expression),
        Expression::ObjectExpression(_)
    ) {
        if let Some(options) = &mut result {
            unprove_deadlines(options, ctx, expression.span());
            pattern_arrays::sources::add_holders(options, expression, ctx);
        }
    }
    Ok(result)
}

pub(in crate::integration_tests::test_config::vitest::project_arrays) fn unprove_deadlines(
    options: &mut Options,
    ctx: &Ctx<'_, '_>,
    span: Span,
) {
    for slot in [&mut options.deadlines.case, &mut options.deadlines.hook] {
        let unproved = DeadlineUnknownReason::UnprovedBinding;
        if let Some(declaration) = slot {
            declaration.value = DeadlineValue::Unknown(unproved);
        } else {
            *slot = Some(deadlines::unknown(unproved, ctx.path, Some(span)));
        }
    }
}

fn expression_object_options_inner(
    expression: &Expression<'_>,
    ctx: &mut Ctx<'_, '_>,
    from_spread: bool,
) -> Result<Option<Options>> {
    match unwrap_ts_wrappers(expression) {
        Expression::Identifier(identifier) => {
            let name = identifier.name.as_str();
            if let Some(expression) = ctx.bindings.get(name).copied() {
                if let Some(import) = ctx.module_require_import(name, expression) {
                    return ctx.with_module_scope(|module_ctx| {
                        imported_options_from(&import, module_ctx.path, module_ctx, from_spread)
                    });
                }
                let Some(object) = expression_object(expression, &ctx.bindings) else {
                    return Ok(None);
                };
                let key = format!("obj:{}:{}:{}", name, object.span.start, object.span.end);
                if !ctx.object_seen.insert(key.clone()) {
                    return Ok(None);
                }
                let result = ctx.with_binding_scope(name, expression, |scope_ctx| {
                    let mut options = project_options(object, scope_ctx)?;
                    options.incomplete_projects |=
                        from_spread && object_expr_has_getter(object, &scope_ctx.bindings);
                    Ok(Some(options))
                });
                ctx.object_seen.remove(&key);
                return result;
            }
            if let Some(import) = ctx.imports.get(name).cloned() {
                return imported_options_from(&import, ctx.path, ctx, from_spread);
            }
            Ok(None)
        }
        Expression::StaticMemberExpression(member) => {
            let ops = if from_spread {
                spread_member_ops()
            } else {
                super::object_member_ops()
            };
            members::namespace_member_options(member, ctx, &ops)
        }
        Expression::CallExpression(call) if call.arguments.is_empty() => {
            let ops = if from_spread {
                spread_call_ops()
            } else {
                super::object_call_ops()
            };
            super::calls::call_object_options(&call.callee, ctx, &ops)
        }
        Expression::CallExpression(_) => Ok(None),
        _ => {
            let Some(object) = expression_object(expression, &ctx.bindings) else {
                return Ok(None);
            };
            let mut options = project_options(object, ctx)?;
            options.incomplete_projects |=
                from_spread && object_expr_has_getter(object, &ctx.bindings);
            Ok(Some(options))
        }
    }
}

fn spread_member_ops() -> members::ObjectMemberOps<Options> {
    members::ObjectMemberOps {
        project_options: |object, ctx| {
            let mut options = project_options(object, ctx)?;
            options.incomplete_projects |= object_expr_has_getter(object, &ctx.bindings);
            Ok(options)
        },
        imported_options: |import, ctx| imported_options_from(import, ctx.path, ctx, true),
        ..super::object_member_ops()
    }
}

fn spread_call_ops() -> super::calls::ObjectCallOps<Options> {
    super::calls::ObjectCallOps {
        expression_object_options: |expr, ctx| {
            expression_object_options_with_spread(expr, ctx, true)
        },
        ..super::object_call_ops()
    }
}

pub(super) fn imported_options(
    import: &ImportBinding,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Option<Options>> {
    imported_options_from(import, ctx.path, ctx, false)
}
