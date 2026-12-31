use super::super::spreads::Scope;
use super::super::{apply_object_properties, apply_property, assign, shared, JestRawOptions};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use anyhow::Result;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};
use std::collections::{BTreeMap, BTreeSet};

mod params;
use params::{apply_param_object, apply_param_property};

#[derive(Clone, Copy)]
pub(super) enum ParamValue<'a> {
    Site(&'a Expression<'a>),
    Target(&'a Expression<'a>),
    Omitted,
}

pub(super) struct EvalEnv<'a> {
    pub(super) bindings: &'a BTreeMap<String, &'a Expression<'a>>,
    pub(super) source: &'a str,
    pub(super) scope: &'a Scope<'a>,
}

pub(super) struct FactoryCtx<'a> {
    pub(super) params: BTreeMap<&'a str, ParamValue<'a>>,
    pub(super) site: EvalEnv<'a>,
    pub(super) target: EvalEnv<'a>,
    pub(super) callee: &'a super::post_writes::CalleeEnv<'a>,
    pub(super) path: &'a std::path::Path,
}

fn resolve_param<'a>(expr: &Expression<'_>, ctx: &FactoryCtx<'a>) -> Option<ParamValue<'a>> {
    let raw = unwrap_ts_wrappers(expr);
    if let Expression::Identifier(id) = raw {
        if let Some(param) = ctx.params.get(id.name.as_str()).copied() {
            return Some(param);
        }
    }
    let resolved = unwrap_ts_wrappers(shared::expression_value(expr, ctx.target.bindings));
    let Expression::Identifier(id) = resolved else {
        return None;
    };
    ctx.params.get(id.name.as_str()).copied()
}

pub(super) fn apply_factory_body(
    expr: &Expression<'_>,
    ctx: &FactoryCtx<'_>,
    seen: &mut BTreeSet<String>,
    options: &mut JestRawOptions,
) -> Result<bool> {
    if let Some(param) = resolve_param(expr, ctx) {
        return apply_param_object(param, ctx, seen, options);
    }
    let ident = match unwrap_ts_wrappers(expr) {
        Expression::Identifier(id) => Some(id.name.as_str()),
        _ => None,
    };
    let resolved = unwrap_ts_wrappers(shared::expression_value(expr, ctx.target.bindings));
    let ok = if let Some(assign_call) = assign::as_object_assign(resolved) {
        let mut all_ok = true;
        for argument in &assign_call.arguments {
            let Some(arg_expr) = argument.as_expression() else {
                return Ok(false);
            };
            if !apply_factory_body(arg_expr, ctx, seen, options)? {
                all_ok = false;
                break;
            }
        }
        all_ok
    } else if let Expression::ObjectExpression(obj) = resolved {
        apply_factory_object(obj, ctx, seen, options)?
    } else {
        ctx.target.scope.apply_import(resolved, options)?
    };
    if ok {
        if let Some(name) = ident {
            super::post_writes::apply_ident_writes(
                name,
                ctx.target.bindings,
                ctx.callee,
                ctx.path,
                options,
            )?;
        }
    }
    Ok(ok)
}

fn apply_factory_object(
    object: &ObjectExpression<'_>,
    ctx: &FactoryCtx<'_>,
    seen: &mut BTreeSet<String>,
    options: &mut JestRawOptions,
) -> Result<bool> {
    for property in &object.properties {
        match property {
            ObjectPropertyKind::SpreadProperty(spread) => {
                if !apply_factory_spread(&spread.argument, ctx, seen, options)? {
                    return Ok(false);
                }
            }
            ObjectPropertyKind::ObjectProperty(prop) => {
                apply_factory_property(prop, ctx, options)?;
            }
            ObjectPropertyKind::MethodProperty(_) => {}
        }
    }
    Ok(true)
}

fn apply_factory_spread(
    argument: &Expression<'_>,
    ctx: &FactoryCtx<'_>,
    seen: &mut BTreeSet<String>,
    options: &mut JestRawOptions,
) -> Result<bool> {
    if let Some(param) = resolve_param(argument, ctx) {
        return apply_param_object(param, ctx, seen, options);
    }
    let resolved = unwrap_ts_wrappers(shared::expression_value(argument, ctx.target.bindings));
    if let Expression::CallExpression(call) = resolved {
        if assign::as_object_assign(resolved).is_some() {
            return apply_factory_body(argument, ctx, seen, options);
        }
        if ctx.target.scope.apply_import(argument, options)? {
            return Ok(true);
        }
        return super::apply_factory_call(
            call,
            ctx.target.bindings,
            ctx.target.source,
            ctx.target.scope,
            options,
        );
    }
    let ok = if let Some(target_obj) =
        shared::expression_config_object(argument, ctx.target.bindings, seen)
    {
        apply_factory_object(target_obj, ctx, seen, options)?
    } else {
        ctx.target.scope.apply_import(argument, options)?
    };
    if ok {
        if let Expression::Identifier(id) = unwrap_ts_wrappers(argument) {
            super::post_writes::apply_ident_writes(
                id.name.as_str(),
                ctx.target.bindings,
                ctx.callee,
                ctx.path,
                options,
            )?;
        }
    }
    Ok(ok)
}

fn apply_factory_property(
    prop: &oxc_ast::ast::ObjectProperty<'_>,
    ctx: &FactoryCtx<'_>,
    options: &mut JestRawOptions,
) -> Result<()> {
    let Some(key) = shared::property_key_name(&prop.key) else {
        return Ok(());
    };
    if let Some(param) = resolve_param(&prop.value, ctx) {
        return apply_param_property(&key, param, ctx, options);
    }
    let value = unwrap_ts_wrappers(shared::expression_value(&prop.value, ctx.target.bindings));
    apply_property(
        &key,
        value,
        ctx.target.bindings,
        ctx.target.source,
        ctx.target.scope,
        options,
    )
}
