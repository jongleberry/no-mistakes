use super::super::spreads::Scope;
use super::super::{record_unresolved_jest_config, setup, JestRawOptions};
use super::eval::EvalEnv;
use super::{commit, export, function, post_writes};
use crate::codebase::ts_source::line_number;
use anyhow::Result;
use oxc_ast::ast::{CallExpression, Expression};
use oxc_span::GetSpan;
use std::collections::BTreeMap;

/// Evaluates a same-file helper function call when `call.callee` resolves to
/// a local function declaration, function expression, or arrow function.
pub(super) fn try_apply_same_file_call(
    call: &CallExpression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    scope: &Scope<'_>,
    options: &mut JestRawOptions,
) -> Result<bool> {
    let fn_decls = export::top_level_functions(scope.program);
    let Some(callee) = export::resolve_callee_expr(&call.callee, bindings, &fn_decls) else {
        return Ok(false);
    };
    let mut candidate = JestRawOptions::default();
    let evaluated = (|| -> Option<bool> {
        let next_scope = scope.with_local_callee(callee.span_start())?;
        let (params_def, body_expr) = function::extract_callable(callee)?;
        let call_args: Vec<_> = call
            .arguments
            .iter()
            .map(|a| a.as_expression())
            .collect::<Option<_>>()?;
        let params = commit::bind_params(&params_def, &call_args, bindings);
        let site = EvalEnv {
            bindings,
            source,
            scope,
        };
        let callee_env = post_writes::CalleeEnv {
            program: scope.program,
            bindings,
            source,
            scope: &next_scope,
        };
        post_writes::eval_local(
            body_expr,
            params,
            &site,
            &callee_env,
            scope.path,
            &mut candidate,
        )
        .ok()
    })()
    .unwrap_or(false);
    if evaluated {
        commit::commit_candidate(options, candidate);
        return Ok(true);
    }
    mark_factory_fallback(call, bindings, source, scope, options)?;
    Ok(true)
}

pub(super) fn mark_factory_fallback(
    call: &CallExpression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    scope: &Scope<'_>,
    options: &mut JestRawOptions,
) -> Result<()> {
    commit::apply_fallback_args(call, bindings, source, scope, options)?;
    let line = line_number(source, call.span().start) as u32;
    record_unresolved_jest_config(scope.path, line);
    super::super::environment::opaque_may_override(source, call.span().start, scope.path, options);
    options.test_match_has_dynamic = true;
    options.partly_read = true;
    setup::add(
        options,
        setup::unread(None, source, &call.callee, scope.path, line),
    );
    Ok(())
}
