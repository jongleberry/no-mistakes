//! Call-expression evaluation for embedded EXPLAIN ANALYZE rollback tracking.
use super::expr::{eval_after, eval_expr};
use super::flow::{Analyzer, ExitStates, FlowState, RecordedCall};
use super::helpers::{call_executor_id, eval_helper_callback, resolve_imported_callee};
use super::sql::{dynamic_prefix, tx_action, SqlTxAction};
use super::RollbackStatus;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression};

pub(super) fn eval_call<'a>(
    analyzer: &mut Analyzer<'a>,
    call: &CallExpression<'a>,
    state: FlowState,
) -> ExitStates {
    let helper_target = resolve_imported_callee(analyzer, &call.callee);
    let mut exits = eval_expr(analyzer, &call.callee, state);
    for (idx, arg) in call.arguments.iter().enumerate() {
        let Some(expr) = arg.as_expression() else {
            continue;
        };
        if let Some((specifier, export)) = &helper_target {
            if eval_helper_callback(analyzer, expr, specifier, export, idx) {
                continue;
            }
        }
        exits = eval_after(exits, |s| eval_expr(analyzer, expr, s));
    }
    let Some(mut cur) = exits.normal.take() else {
        return exits;
    };
    let span = (call.span.start, call.span.end);
    if let Some(fact) = analyzer.call_map.get(&span).copied() {
        let exec = call_executor_id(analyzer, call);
        let action = fact
            .sql_text
            .as_deref()
            .map(tx_action)
            .unwrap_or(SqlTxAction::None);
        let in_transaction = exec.is_some_and(|id| cur.in_tx.contains(&id));
        let prefix = fact
            .sql_text
            .is_none()
            .then(|| dynamic_prefix(call, &analyzer.const_strings))
            .flatten();
        analyzer.recorded_in_fn.push((
            span,
            RecordedCall {
                in_transaction,
                exec,
                dynamic_prefix: prefix,
                helper: analyzer.active_helper.clone(),
            },
        ));
        match action {
            SqlTxAction::Begin => {
                if let Some(id) = exec {
                    cur.in_tx.insert(id);
                }
            }
            SqlTxAction::Rollback => {
                if let Some(id) = exec {
                    cur.apply_tx_rollback(id);
                }
            }
            SqlTxAction::Commit => {
                if let Some(id) = exec {
                    cur.apply_tx_commit(id);
                }
            }
            SqlTxAction::None => {
                cur.writes.insert(span, (exec, RollbackStatus::Pending));
                exits.throw_exit = FlowState::join(exits.throw_exit, Some(cur.clone()));
            }
        }
        exits.normal = Some(cur);
        return exits;
    }
    apply_method_tx_boundary(analyzer, call, &mut cur);
    if cur
        .writes
        .values()
        .any(|(_, s)| *s == RollbackStatus::Pending)
    {
        exits.throw_exit = FlowState::join(exits.throw_exit, Some(cur.clone()));
    }
    exits.normal = Some(cur);
    exits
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
