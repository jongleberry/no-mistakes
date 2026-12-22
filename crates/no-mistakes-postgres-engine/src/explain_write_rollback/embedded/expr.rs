//! Expression-level evaluation for embedded EXPLAIN ANALYZE rollback tracking.
use super::call::eval_call;
use super::flow::{Analyzer, ExitStates, FlowState};
use super::helpers::eval_arrow;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{AssignmentTarget, ChainElement, Expression, ObjectPropertyKind};

pub(super) fn eval_expr<'a>(
    analyzer: &mut Analyzer<'a>,
    expr: &Expression<'a>,
    state: FlowState,
) -> ExitStates {
    match unwrap_ts_wrappers(expr) {
        Expression::CallExpression(call) => eval_call(analyzer, call, state),
        Expression::AwaitExpression(awaited) => eval_expr(analyzer, &awaited.argument, state),
        Expression::ChainExpression(chain) => eval_chain(analyzer, &chain.expression, state),
        Expression::AssignmentExpression(assign) => {
            let mut exits = eval_expr(analyzer, &assign.right, state);
            if let Some(cur) = exits.normal.as_mut() {
                if let AssignmentTarget::AssignmentTargetIdentifier(id) = &assign.left {
                    analyzer.reassign_binding(id.name.as_str(), cur);
                }
            }
            exits
        }
        Expression::ConditionalExpression(cond) => {
            let mut test = eval_expr(analyzer, &cond.test, state);
            let Some(after) = test.normal.take() else {
                return test;
            };
            let c = eval_expr(analyzer, &cond.consequent, after.clone());
            let a = eval_expr(analyzer, &cond.alternate, after);
            test.join(c).join(a)
        }
        Expression::LogicalExpression(logic) => {
            let mut left = eval_expr(analyzer, &logic.left, state);
            let Some(after) = left.normal.take() else {
                return left;
            };
            let right = eval_expr(analyzer, &logic.right, after.clone());
            left.join(ExitStates::normal_only(after)).join(right)
        }
        Expression::ArrowFunctionExpression(arrow) => {
            eval_arrow(analyzer, arrow, None);
            ExitStates::normal_only(state)
        }
        Expression::FunctionExpression(func) => {
            analyzer.eval_function_decl(func);
            ExitStates::normal_only(state)
        }
        other => eval_compound_expr(analyzer, other, state),
    }
}

fn eval_chain<'a>(
    analyzer: &mut Analyzer<'a>,
    elem: &ChainElement<'a>,
    state: FlowState,
) -> ExitStates {
    match elem {
        ChainElement::CallExpression(call) => eval_call(analyzer, call, state),
        ChainElement::StaticMemberExpression(m) => eval_expr(analyzer, &m.object, state),
        ChainElement::ComputedMemberExpression(m) => {
            let exits = eval_expr(analyzer, &m.object, state);
            eval_after(exits, |s| eval_expr(analyzer, &m.expression, s))
        }
        _ => ExitStates::normal_only(state),
    }
}

fn eval_compound_expr<'a>(
    analyzer: &mut Analyzer<'a>,
    expr: &Expression<'a>,
    state: FlowState,
) -> ExitStates {
    match expr {
        Expression::SequenceExpression(seq) => eval_expr_list(analyzer, &seq.expressions, state),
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
                match prop {
                    ObjectPropertyKind::ObjectProperty(p) => {
                        exits = eval_after(exits, |s| eval_expr(analyzer, &p.value, s));
                    }
                    ObjectPropertyKind::SpreadProperty(sp) => {
                        exits = eval_after(exits, |s| eval_expr(analyzer, &sp.argument, s));
                    }
                    ObjectPropertyKind::MethodProperty(_) => {}
                }
            }
            exits
        }
        Expression::BinaryExpression(bin) => {
            let exits = eval_expr(analyzer, &bin.left, state);
            eval_after(exits, |s| eval_expr(analyzer, &bin.right, s))
        }
        Expression::UnaryExpression(un) => eval_expr(analyzer, &un.argument, state),
        Expression::TemplateLiteral(tpl) => eval_expr_list(analyzer, &tpl.expressions, state),
        Expression::TaggedTemplateExpression(tag) => {
            let exits = eval_expr(analyzer, &tag.tag, state);
            eval_after(exits, |s| {
                eval_expr_list(analyzer, &tag.quasi.expressions, s)
            })
        }
        Expression::NewExpression(new_expr) => {
            let mut exits = eval_expr(analyzer, &new_expr.callee, state);
            for arg in &new_expr.arguments {
                if let Some(e) = arg.as_expression() {
                    exits = eval_after(exits, |s| eval_expr(analyzer, e, s));
                }
            }
            exits
        }
        Expression::StaticMemberExpression(m) => eval_expr(analyzer, &m.object, state),
        Expression::ComputedMemberExpression(m) => {
            let exits = eval_expr(analyzer, &m.object, state);
            eval_after(exits, |s| eval_expr(analyzer, &m.expression, s))
        }
        _ => ExitStates::normal_only(state),
    }
}

fn eval_expr_list<'a>(
    analyzer: &mut Analyzer<'a>,
    exprs: &[Expression<'a>],
    state: FlowState,
) -> ExitStates {
    let mut exits = ExitStates::normal_only(state);
    for expr in exprs {
        exits = eval_after(exits, |s| eval_expr(analyzer, expr, s));
    }
    exits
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
