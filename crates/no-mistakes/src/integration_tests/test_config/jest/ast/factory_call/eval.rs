use super::super::spreads::Scope;
use super::super::{apply_object_properties, apply_property, assign, shared, JestRawOptions};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use anyhow::Result;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};
use std::collections::{BTreeMap, BTreeSet};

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
    let resolved = unwrap_ts_wrappers(shared::expression_value(expr, ctx.target.bindings));
    if let Some(assign_call) = assign::as_object_assign(resolved) {
        for argument in &assign_call.arguments {
            let Some(arg_expr) = argument.as_expression() else {
                return Ok(false);
            };
            if !apply_factory_body(arg_expr, ctx, seen, options)? {
                return Ok(false);
            }
        }
        return Ok(true);
    }
    if let Expression::ObjectExpression(obj) = resolved {
        return apply_factory_object(obj, ctx, seen, options);
    }
    ctx.target.scope.apply_import(resolved, options)
}

fn apply_param_object(
    param: ParamValue<'_>,
    ctx: &FactoryCtx<'_>,
    seen: &mut BTreeSet<String>,
    options: &mut JestRawOptions,
) -> Result<bool> {
    let (expr, env) = match param {
        ParamValue::Omitted => return Ok(true),
        ParamValue::Site(expr) => (expr, &ctx.site),
        ParamValue::Target(expr) => (expr, &ctx.target),
    };
    let resolved = unwrap_ts_wrappers(shared::expression_value(expr, env.bindings));
    if let Some(assign_call) = assign::as_object_assign(resolved) {
        assign::apply_object_assign(
            assign_call,
            env.bindings,
            env.source,
            env.scope,
            seen,
            options,
        )?;
        return Ok(true);
    }
    if let Expression::ObjectExpression(obj) = resolved {
        apply_object_properties(obj, env.bindings, env.source, env.scope, seen, options)?;
        return Ok(true);
    }
    env.scope.apply_import(resolved, options)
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
    if assign::as_object_assign(resolved).is_some() {
        return apply_factory_body(argument, ctx, seen, options);
    }
    if let Some(target_obj) = shared::expression_config_object(argument, ctx.target.bindings, seen)
    {
        return apply_factory_object(target_obj, ctx, seen, options);
    }
    ctx.target.scope.apply_import(argument, options)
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

fn apply_param_property(
    key: &str,
    param: ParamValue<'_>,
    ctx: &FactoryCtx<'_>,
    options: &mut JestRawOptions,
) -> Result<()> {
    match param {
        ParamValue::Omitted => {}
        ParamValue::Site(arg) => {
            let site_val = shared::expression_value(arg, ctx.site.bindings);
            apply_property(
                key,
                site_val,
                ctx.site.bindings,
                ctx.site.source,
                ctx.site.scope,
                options,
            )?;
        }
        ParamValue::Target(def) => {
            let target_val = shared::expression_value(def, ctx.target.bindings);
            apply_property(
                key,
                target_val,
                ctx.target.bindings,
                ctx.target.source,
                ctx.target.scope,
                options,
            )?;
        }
    }
    Ok(())
}
