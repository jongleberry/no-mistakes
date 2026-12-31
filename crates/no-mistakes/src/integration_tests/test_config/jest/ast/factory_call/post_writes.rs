use super::super::spreads::Scope;
use super::super::{assignments, record_unresolved_jest_config, setup, JestRawOptions};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use anyhow::Result;
use oxc_ast::ast::{Expression, Program};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(super) struct CalleeEnv<'a> {
    pub(super) program: &'a Program<'a>,
    pub(super) bindings: &'a BTreeMap<String, &'a Expression<'a>>,
    pub(super) source: &'a str,
    pub(super) scope: &'a Scope<'a>,
}

pub(super) fn eval_local<'a>(
    body_expr: &'a Expression<'a>,
    params: BTreeMap<&'a str, super::eval::ParamValue<'a>>,
    site: &super::eval::EvalEnv<'a>,
    callee: &CalleeEnv<'a>,
    path: &Path,
    candidate: &mut JestRawOptions,
) -> Result<bool> {
    let target_bindings = shadow_params(callee.bindings, &params);
    let ctx = super::eval::FactoryCtx {
        params,
        site: super::eval::EvalEnv {
            bindings: site.bindings,
            source: site.source,
            scope: site.scope,
        },
        target: super::eval::EvalEnv {
            bindings: &target_bindings,
            source: callee.source,
            scope: callee.scope,
        },
        callee,
        path,
    };
    super::eval::apply_factory_body(body_expr, &ctx, &mut BTreeSet::new(), candidate)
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

pub(super) fn apply_ident_writes(
    name: &str,
    target_bindings: &BTreeMap<String, &Expression<'_>>,
    callee: &CalleeEnv<'_>,
    path: &Path,
    options: &mut JestRawOptions,
) -> Result<()> {
    let mut ref_names = BTreeSet::new();
    collect_ident_chain(name, target_bindings, &mut ref_names);
    if ref_names.is_empty() {
        return Ok(());
    }
    if let Some((line, deps)) = assignments::apply(
        callee.program,
        &ref_names,
        callee.bindings,
        callee.source,
        callee.scope,
        options,
    )? {
        options.partly_read = true;
        options.test_match_has_dynamic = true;
        record_unresolved_jest_config(path, line);
        setup::add(options, deps);
    }
    Ok(())
}

fn collect_ident_chain(
    name: &str,
    bindings: &BTreeMap<String, &Expression<'_>>,
    out: &mut BTreeSet<String>,
) {
    let Some(bound) = bindings.get(name).copied() else {
        return;
    };
    if !out.insert(name.to_string()) {
        return;
    }
    if let Expression::Identifier(id) = unwrap_ts_wrappers(bound) {
        collect_ident_chain(id.name.as_str(), bindings, out);
    }
}
