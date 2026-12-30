//! Evaluates a required/imported local Jest config factory call such as
//! `module.exports = make({ setupFilesAfterEnv: [...] })` or `require("./base")({ ... })`.

mod commit;
mod eval;
mod export;
mod function;
mod reexport;

use super::super::super::shared_project_arrays as project_imports;
use super::spreads::Scope;
use super::{factory, setup, shared, JestRawOptions};
use crate::codebase::ts_source::{line_number, unwrap_ts_wrappers};
use crate::integration_tests::runner_config::record_unresolved_jest_config;
use anyhow::Result;
use eval::{apply_factory_body, EvalEnv, FactoryCtx, ParamValue};
use export::{lookup_export, top_level_functions, ExportLookup};
use function::extract_callable;
use oxc_ast::ast::{CallExpression, Expression, Program};
use oxc_span::GetSpan;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Evaluates `module.exports = make(arg)` when `make` resolves to a local JS/TS file.
pub(super) fn parse_exported_factory_call(
    program: &Program<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    scope: &Scope<'_>,
) -> Result<Option<JestRawOptions>> {
    let Some(exported) = factory::exported_expression(program) else {
        return Ok(None);
    };
    let Expression::CallExpression(call) =
        unwrap_ts_wrappers(shared::expression_value(exported, bindings))
    else {
        return Ok(None);
    };
    let mut options = JestRawOptions::default();
    if apply_factory_call(call, bindings, source, scope, &mut options)? {
        Ok(Some(options))
    } else {
        Ok(None)
    }
}

/// Attempt to apply `expr` if it is a call to a local non-`node_modules` imported factory.
pub(super) fn try_apply_factory_call(
    expr: &Expression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    scope: &Scope<'_>,
    options: &mut JestRawOptions,
) -> Result<bool> {
    let Expression::CallExpression(call) = unwrap_ts_wrappers(expr) else {
        return Ok(false);
    };
    apply_factory_call(call, bindings, source, scope, options)
}

/// Evaluates a local non-`node_modules` imported factory `call` into `options`.
pub(super) fn apply_factory_call(
    call: &CallExpression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    scope: &Scope<'_>,
    options: &mut JestRawOptions,
) -> Result<bool> {
    let Some((path, imported)) = scope.resolve_local_import_with_bindings(&call.callee, bindings)
    else {
        return Ok(false);
    };
    options.imported_configs.insert(path.clone());
    let mut candidate = JestRawOptions::default();
    let call_args: Option<Vec<_>> = call.arguments.iter().map(|a| a.as_expression()).collect();
    let site = EvalEnv {
        bindings,
        source,
        scope,
    };
    let evaluated = call_args.is_some_and(|args| {
        evaluate_imported(
            &path,
            &imported,
            &args,
            &site,
            true,
            &mut candidate,
            options,
        )
    });
    if evaluated {
        commit::commit_candidate(options, candidate);
        return Ok(true);
    }
    commit::apply_fallback_args(call, bindings, source, scope, options)?;
    let line = line_number(source, call.span().start) as u32;
    record_unresolved_jest_config(scope.path, line);
    options.test_match_has_dynamic = true;
    options.partly_read = true;
    setup::add(
        options,
        setup::unread(None, source, &call.callee, scope.path, line),
    );
    Ok(true)
}

fn evaluate_imported(
    path: &Path,
    imported: &str,
    call_args: &[&Expression<'_>],
    site: &EvalEnv<'_>,
    can_reexport: bool,
    candidate: &mut JestRawOptions,
    options: &mut JestRawOptions,
) -> bool {
    let is_script = matches!(
        path.extension().and_then(|ext| ext.to_str()),
        Some("js" | "jsx" | "cjs" | "mjs" | "ts" | "tsx" | "cts" | "mts")
    );
    if !is_script {
        return false;
    }
    project_imports::read_imported_program(path, |callee_program, callee_source| {
        let callee_bindings = shared::top_level_object_bindings(callee_program);
        let fn_decls = top_level_functions(callee_program);
        let callee_scope = Scope::new(
            callee_program,
            path,
            site.scope.resolver(),
            site.scope.ancestors(),
        );
        match lookup_export(
            callee_program,
            imported,
            &callee_bindings,
            &fn_decls,
            &callee_scope,
        ) {
            ExportLookup::Local(callee) => {
                let Some((params_def, body_expr)) = extract_callable(callee) else {
                    return Ok(false);
                };
                let params = params_def
                    .iter()
                    .enumerate()
                    .map(|(i, p)| {
                        let val = match (call_args.get(i), p.default) {
                            (Some(arg), _) => ParamValue::Site(arg),
                            (None, Some(def)) => ParamValue::Target(def),
                            (None, None) => ParamValue::Omitted,
                        };
                        (p.name, val)
                    })
                    .collect();
                let ctx = FactoryCtx {
                    params,
                    site: EvalEnv {
                        bindings: site.bindings,
                        source: site.source,
                        scope: site.scope,
                    },
                    target: EvalEnv {
                        bindings: &callee_bindings,
                        source: callee_source,
                        scope: &callee_scope,
                    },
                };
                apply_factory_body(body_expr, &ctx, &mut BTreeSet::new(), candidate)
            }
            ExportLookup::Reexport(next_path, next_imported) if can_reexport => {
                options.imported_configs.insert(next_path.clone());
                Ok(evaluate_imported(
                    &next_path,
                    &next_imported,
                    call_args,
                    site,
                    false,
                    candidate,
                    options,
                ))
            }
            ExportLookup::StarReexport(sources) if can_reexport => {
                Ok(reexport::evaluate_star_reexport(
                    sources,
                    imported,
                    call_args,
                    site,
                    candidate,
                    options,
                    evaluate_imported,
                ))
            }
            _ => Ok(false),
        }
    })
    .unwrap_or(false)
}
