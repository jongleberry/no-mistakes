//! Call-expression evaluation for embedded EXPLAIN ANALYZE rollback tracking.
use super::expr::{eval_after, eval_expr};
use super::flow::{Analyzer, ExitStates, FlowState};
use super::helpers::{call_executor_id, eval_helper_callback, resolve_imported_callee};
use super::sql::{dynamic_prefix, sql_steps, SqlStep};
use super::RollbackStatus;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Argument, CallExpression, Expression};

pub(super) fn eval_call<'a>(
    analyzer: &mut Analyzer<'a>,
    call: &CallExpression<'a>,
    state: FlowState,
) -> ExitStates {
    let helper_target = resolve_imported_callee(analyzer, &call.callee);
    let mut exits = eval_expr(analyzer, &call.callee, state);
    for (idx, arg) in call.arguments.iter().enumerate() {
        let expr = match arg {
            Argument::SpreadElement(sp) => &sp.argument,
            other => match other.as_expression() {
                Some(e) => e,
                None => continue,
            },
        };
        if let Some((specifier, export)) = &helper_target {
            if !matches!(arg, Argument::SpreadElement(_))
                && eval_helper_callback(analyzer, expr, specifier, export, idx)
            {
                continue;
            }
        }
        exits = eval_after(exits, |s| eval_expr(analyzer, expr, s));
    }
    let Some(mut cur) = exits.normal.take() else {
        return exits;
    };
    let span = (call.span.start, call.span.end);
    let handle = analyzer.apply_handle_call(call, &mut cur);
    if let Some(fact) = analyzer.call_map.get(&span).copied() {
        let exec = handle.or_else(|| call_executor_id(analyzer, call));
        let prefix = fact
            .sql_text
            .is_none()
            .then(|| dynamic_prefix(call))
            .flatten();
        if !fact.variants.is_empty() {
            let mut joined_normal: Option<FlowState> = None;
            for variant in &fact.variants {
                let mut branch = cur.clone();
                apply_sql_steps(
                    analyzer,
                    span,
                    exec,
                    &prefix,
                    &variant.sql_text,
                    &mut branch,
                );
                if has_pending_write(&branch) {
                    exits.throw_exit = FlowState::join(exits.throw_exit, Some(branch.clone()));
                }
                joined_normal = FlowState::join(joined_normal, Some(branch));
            }
            exits.normal = joined_normal;
            return exits;
        }
        if let Some(sql) = fact.sql_text.as_deref() {
            apply_sql_steps(analyzer, span, exec, &prefix, sql, &mut cur);
        } else {
            let in_tx = exec.is_some_and(|id| cur.is_in_tx(id));
            analyzer.record_call(span, in_tx, exec, prefix);
            cur.record_write(span, exec);
        }
        if has_pending_write(&cur) {
            exits.throw_exit = FlowState::join(exits.throw_exit, Some(cur.clone()));
        }
        exits.normal = Some(cur);
        return exits;
    }
    if handle.is_none() {
        apply_method_tx_boundary(analyzer, call, &mut cur);
    }
    if has_pending_write(&cur) {
        exits.throw_exit = FlowState::join(exits.throw_exit, Some(cur.clone()));
    }
    exits.normal = Some(cur);
    exits
}

fn apply_sql_steps(
    analyzer: &mut Analyzer<'_>,
    span: (u32, u32),
    exec: Option<u32>,
    prefix: &Option<String>,
    sql: &str,
    cur: &mut FlowState,
) {
    let mut recorded = false;
    for step in sql_steps(sql) {
        match step {
            SqlStep::Begin => {
                if let Some(id) = exec {
                    cur.apply_tx_begin(id);
                }
            }
            SqlStep::Rollback => {
                if let Some(id) = exec {
                    cur.apply_tx_rollback(id);
                }
            }
            SqlStep::Commit => {
                if let Some(id) = exec {
                    cur.apply_tx_commit(id);
                }
            }
            SqlStep::Write(_) => {
                let in_tx = exec.is_some_and(|id| cur.is_in_tx(id));
                analyzer.record_call(span, in_tx, exec, prefix.clone());
                cur.record_write(span, exec);
                recorded = true;
            }
            SqlStep::Unanalyzable(_) => {
                analyzer.record_call(span, false, exec, prefix.clone());
                recorded = true;
            }
        }
    }
    if !recorded {
        let in_tx = exec.is_some_and(|id| cur.is_in_tx(id));
        analyzer.record_call(span, in_tx, exec, prefix.clone());
    }
}

fn has_pending_write(state: &FlowState) -> bool {
    state
        .writes
        .values()
        .any(|(_, s)| *s == RollbackStatus::Pending)
}

fn apply_method_tx_boundary(
    analyzer: &Analyzer<'_>,
    call: &CallExpression<'_>,
    cur: &mut FlowState,
) {
    if call.optional {
        return;
    }
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return;
    };
    if member.optional {
        return;
    }
    let Expression::Identifier(id) = unwrap_ts_wrappers(&member.object) else {
        return;
    };
    let Some(exec) = analyzer.lookup_binding(id.name.as_str()) else {
        return;
    };
    match member.property.name.as_str() {
        "rollback" => cur.apply_tx_rollback(exec),
        "commit" => cur.apply_tx_commit(exec),
        _ => {}
    }
}
