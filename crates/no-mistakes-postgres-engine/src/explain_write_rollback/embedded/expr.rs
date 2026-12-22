//! Expression-level evaluation and unknown-node fallback for rollback tracking.
use super::call::eval_call;
use super::flow::{Analyzer, ExitStates, FlowState};
use super::helpers::{eval_arrow, eval_function};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrowFunctionExpression, AssignmentExpression, AssignmentTarget, CallExpression, Expression,
    Function, ObjectPropertyKind, Statement,
};
use oxc_ast_visit::{walk, Visit};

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
        Expression::FunctionExpression(func) => {
            eval_function(analyzer, func, None);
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
                match prop {
                    ObjectPropertyKind::ObjectProperty(p) => {
                        exits = eval_after(exits, |s| eval_expr(analyzer, &p.value, s));
                    }
                    ObjectPropertyKind::MethodProperty(m) => {
                        eval_function(analyzer, &m.value, None);
                    }
                    ObjectPropertyKind::SpreadProperty(sp) => {
                        exits = eval_after(exits, |s| eval_expr(analyzer, &sp.argument, s));
                    }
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
        Expression::SequenceExpression(seq) => {
            let mut exits = ExitStates::normal_only(state);
            for expr in &seq.expressions {
                exits = eval_after(exits, |s| eval_expr(analyzer, expr, s));
            }
            exits
        }
        Expression::StaticMemberExpression(m) => eval_expr(analyzer, &m.object, state),
        other => eval_unknown_expr(analyzer, other, state),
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

pub(super) fn eval_unknown_stmt<'a>(
    analyzer: &mut Analyzer<'a>,
    stmt: &Statement<'a>,
    mut state: FlowState,
) -> ExitStates {
    let mut visitor = NestedVisitor {
        analyzer,
        state: &state,
        touched_tx: false,
    };
    visitor.visit_statement(stmt);
    if visitor.touched_tx {
        state.mark_unknown();
    }
    ExitStates::normal_only(state)
}

fn eval_unknown_expr<'a>(
    analyzer: &mut Analyzer<'a>,
    expr: &Expression<'a>,
    mut state: FlowState,
) -> ExitStates {
    let mut visitor = NestedVisitor {
        analyzer,
        state: &state,
        touched_tx: false,
    };
    visitor.visit_expression(expr);
    if visitor.touched_tx {
        state.mark_unknown();
    }
    ExitStates::normal_only(state)
}

struct NestedVisitor<'a, 'b> {
    analyzer: &'b mut Analyzer<'a>,
    state: &'b FlowState,
    touched_tx: bool,
}

impl<'a> Visit<'a> for NestedVisitor<'a, '_> {
    fn visit_function(&mut self, func: &Function<'a>, _flags: oxc_syntax::scope::ScopeFlags) {
        eval_function(self.analyzer, func, None);
    }

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        eval_arrow(self.analyzer, arrow, None);
    }

    fn visit_assignment_expression(&mut self, assign: &AssignmentExpression<'a>) {
        if let AssignmentTarget::AssignmentTargetIdentifier(id) = &assign.left {
            if self
                .analyzer
                .lookup_binding(id.name.as_str())
                .is_some_and(|b| self.state.tx.contains_key(&b))
            {
                self.touched_tx = true;
            }
        }
        walk::walk_assignment_expression(self, assign);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let span = (call.span.start, call.span.end);
        if self.analyzer.call_map.contains_key(&span) {
            self.touched_tx = true;
        } else if let Expression::StaticMemberExpression(m) = unwrap_ts_wrappers(&call.callee) {
            if matches!(m.property.name.as_str(), "commit" | "rollback") {
                self.touched_tx = true;
            }
        }
        walk::walk_call_expression(self, call);
    }
}
