use super::{
    apply_object_properties, apply_property, assign, shared, unwrap_ts_wrappers, FactoryCtx,
    JestRawOptions, ParamValue,
};
use anyhow::Result;
use oxc_ast::ast::Expression;
use std::collections::BTreeSet;

pub(super) fn apply_param_object(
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

pub(super) fn apply_param_property(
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
