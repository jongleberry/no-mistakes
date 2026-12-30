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

pub(super) fn apply_factory_body(
    expr: &Expression<'_>,
    ctx: &FactoryCtx<'_>,
    seen: &mut BTreeSet<String>,
    options: &mut JestRawOptions,
) -> Result<bool> {
    if let Expression::Identifier(id) = unwrap_ts_wrappers(expr) {
        if let Some(param) = ctx.params.get(id.name.as_str()).copied() {
            return apply_param_object(param, ctx, seen, options);
        }
    }
    let resolved = unwrap_ts_wrappers(shared::expression_value(expr, ctx.target.bindings));
    if let Expression::Identifier(id) = resolved {
        if let Some(param) = ctx.params.get(id.name.as_str()).copied() {
            return apply_param_object(param, ctx, seen, options);
        }
    }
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
                if let Expression::Identifier(id) = unwrap_ts_wrappers(&spread.argument) {
                    if let Some(param) = ctx.params.get(id.name.as_str()).copied() {
                        if !apply_param_object(param, ctx, seen, options)? {
                            return Ok(false);
                        }
                        continue;
                    }
                }
                let resolved = unwrap_ts_wrappers(shared::expression_value(
                    &spread.argument,
                    ctx.target.bindings,
                ));
                if let Expression::Identifier(id) = resolved {
                    if let Some(param) = ctx.params.get(id.name.as_str()).copied() {
                        if !apply_param_object(param, ctx, seen, options)? {
                            return Ok(false);
                        }
                        continue;
                    }
                }
                if assign::as_object_assign(resolved).is_some() {
                    if !apply_factory_body(&spread.argument, ctx, seen, options)? {
                        return Ok(false);
                    }
                } else if let Some(target_obj) =
                    shared::expression_config_object(&spread.argument, ctx.target.bindings, seen)
                {
                    if !apply_factory_object(target_obj, ctx, seen, options)? {
                        return Ok(false);
                    }
                } else if !ctx.target.scope.apply_import(&spread.argument, options)? {
                    return Ok(false);
                }
            }
            ObjectPropertyKind::ObjectProperty(prop) => {
                let Some(key) = shared::property_key_name(&prop.key) else {
                    continue;
                };
                if let Expression::Identifier(id) = unwrap_ts_wrappers(&prop.value) {
                    if let Some(param) = ctx.params.get(id.name.as_str()).copied() {
                        apply_param_property(&key, param, ctx, options)?;
                        continue;
                    }
                }
                let value =
                    unwrap_ts_wrappers(shared::expression_value(&prop.value, ctx.target.bindings));
                if let Expression::Identifier(id) = value {
                    if let Some(param) = ctx.params.get(id.name.as_str()).copied() {
                        apply_param_property(&key, param, ctx, options)?;
                        continue;
                    }
                }
                apply_property(
                    &key,
                    value,
                    ctx.target.bindings,
                    ctx.target.source,
                    ctx.target.scope,
                    options,
                )?;
            }
            ObjectPropertyKind::MethodProperty(_) => {}
        }
    }
    Ok(true)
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
