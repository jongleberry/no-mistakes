use super::super::spreads::Scope;
use super::super::{assign, assignments, record_unresolved_jest_config, setup, JestRawOptions};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use anyhow::Result;
use oxc_ast::ast::{Expression, ObjectPropertyKind, Program};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(super) fn eval_local<'a>(
    body_expr: &'a Expression<'a>,
    params: BTreeMap<&'a str, super::eval::ParamValue<'a>>,
    site: &super::eval::EvalEnv<'a>,
    callee_program: &'a Program<'a>,
    callee_bindings: &BTreeMap<String, &'a Expression<'a>>,
    callee_source: &'a str,
    callee_scope: &Scope<'a>,
    path: &Path,
    candidate: &mut JestRawOptions,
) -> Result<bool> {
    let target_bindings = shadow_params(callee_bindings, &params);
    let ctx = super::eval::FactoryCtx {
        params,
        site: super::eval::EvalEnv {
            bindings: site.bindings,
            source: site.source,
            scope: site.scope,
        },
        target: super::eval::EvalEnv {
            bindings: &target_bindings,
            source: callee_source,
            scope: callee_scope,
        },
    };
    if !super::eval::apply_factory_body(body_expr, &ctx, &mut BTreeSet::new(), candidate)? {
        return Ok(false);
    }
    let env = (callee_program, callee_bindings, callee_source, callee_scope);
    apply_post_writes(body_expr, ctx.target.bindings, env, path, candidate)?;
    Ok(true)
}

pub(super) fn shadow_params<'a>(
    callee_bindings: &BTreeMap<String, &'a Expression<'a>>,
    params: &BTreeMap<&'a str, super::eval::ParamValue<'a>>,
) -> BTreeMap<String, &'a Expression<'a>> {
    let mut target_bindings = callee_bindings.clone();
    for name in params.keys() {
        target_bindings.remove(*name);
    }
    target_bindings
}

pub(super) fn apply_post_writes(
    body_expr: &Expression<'_>,
    target_bindings: &BTreeMap<String, &Expression<'_>>,
    env: (
        &Program<'_>,
        &BTreeMap<String, &Expression<'_>>,
        &str,
        &Scope<'_>,
    ),
    path: &Path,
    candidate: &mut JestRawOptions,
) -> Result<()> {
    let (callee_program, callee_bindings, callee_source, callee_scope) = env;
    let mut ref_names = BTreeSet::new();
    collect_top_names(body_expr, target_bindings, &mut ref_names);
    if ref_names.is_empty() {
        return Ok(());
    }
    if let Some((line, deps)) = assignments::apply(
        callee_program,
        &ref_names,
        callee_bindings,
        callee_source,
        callee_scope,
        candidate,
    )? {
        candidate.partly_read = true;
        candidate.test_match_has_dynamic = true;
        record_unresolved_jest_config(path, line);
        setup::add(candidate, deps);
    }
    Ok(())
}

fn collect_top_names(
    expr: &Expression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    out: &mut BTreeSet<String>,
) {
    let unwrapped = unwrap_ts_wrappers(expr);
    match unwrapped {
        Expression::Identifier(id) => {
            let name = id.name.as_str();
            if let Some(bound) = bindings.get(name).copied() {
                if out.insert(name.to_string()) {
                    collect_top_names(bound, bindings, out);
                }
            }
        }
        Expression::ObjectExpression(obj) => {
            for prop in &obj.properties {
                if let ObjectPropertyKind::SpreadProperty(spread) = prop {
                    collect_top_names(&spread.argument, bindings, out);
                }
            }
        }
        _ => {
            if let Some(call) = assign::as_object_assign(unwrapped) {
                for arg in &call.arguments {
                    if let Some(arg_expr) = arg.as_expression() {
                        collect_top_names(arg_expr, bindings, out);
                    }
                }
            }
        }
    }
}
