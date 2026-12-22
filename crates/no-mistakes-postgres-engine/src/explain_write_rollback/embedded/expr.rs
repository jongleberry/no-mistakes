//! Expression-level evaluation for embedded EXPLAIN ANALYZE rollback tracking.
use super::call::eval_call;
use super::flow::{Analyzer, ExitStates, FlowState};
use super::helpers::eval_arrow;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{AssignmentTarget, Expression, ObjectPropertyKind};

pub(super) fn eval_expr<'a>(
    analyzer: &mut Analyzer<'a>,
    expr: &Expression<'a>,
    state: FlowState,
) -> ExitStates {
    match unwrap_ts_wrappers(expr) {
        Expression::CallExpression(call) => eval_call(analyzer, call, state),
        Expression::AwaitExpression(awaited) => eval_expr(analyzer, &awaited.argument, state),
        Expression::AssignmentExpression(assign) => {
            let mut exits = eval_expr(analyzer, &assign.right, state);
            if let Some(cur) = exits.normal.as_mut() {
                if let AssignmentTarget::AssignmentTargetIdentifier(id) = &assign.left {
                    analyzer.reassign_binding(id.name.as_str(), cur);
                }
            }
            exits
        }
        Expression::ArrowFunctionExpression(arrow) => {
            eval_arrow(analyzer, arrow, None);
            ExitStates::normal_only(state)
        }
        Expression::ArrayExpression(arr) => {
            let mut exits = ExitStates::normal_only(state);
            for el in &arr.elements {
                if let Some(e) = el.as_expression() {
                    exits = eval_after(exits, |s| eval_expr(analyzer, e, s));
                }
            }
            exits
        }
        Expression::ObjectExpression(obj) => {
            let mut exits = ExitStates::normal_only(state);
            for prop in &obj.properties {
                if let ObjectPropertyKind::ObjectProperty(p) = prop {
                    exits = eval_after(exits, |s| eval_expr(analyzer, &p.value, s));
                }
            }
            exits
        }
        Expression::BinaryExpression(bin) => {
            let exits = eval_expr(analyzer, &bin.left, state);
            eval_after(exits, |s| eval_expr(analyzer, &bin.right, s))
        }
        Expression::TemplateLiteral(tpl) => {
            let mut exits = ExitStates::normal_only(state);
            for expr in &tpl.expressions {
                exits = eval_after(exits, |s| eval_expr(analyzer, expr, s));
            }
            exits
        }
        Expression::StaticMemberExpression(m) => eval_expr(analyzer, &m.object, state),
        _ => ExitStates::normal_only(state),
    }
}

pub(super) fn eval_after(
    mut exits: ExitStates,
    next: impl FnOnce(FlowState) -> ExitStates,
) -> ExitStates {
    let Some(cur) = exits.normal.take() else {
        return exits;
    };
    exits.join(next(cur))
}
