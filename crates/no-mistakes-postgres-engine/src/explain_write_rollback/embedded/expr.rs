//! Generic expression-level evaluation and unknown-statement fallback.
use super::call::eval_call;
use super::flow::{Analyzer, ExitStates, FlowState};
use super::helpers::{eval_arrow, eval_function};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrowFunctionExpression, AssignmentExpression, AssignmentTarget, CallExpression,
    ChainExpression, ConditionalExpression, Expression, Function, LogicalExpression, Statement,
    StaticBlock,
};
use oxc_ast_visit::{walk, Visit};

pub(super) fn eval_expr<'a>(
    analyzer: &mut Analyzer<'a>,
    expr: &Expression<'a>,
    state: FlowState,
) -> ExitStates {
    let mut visitor = ExprEvalVisitor {
        analyzer,
        exits: ExitStates::normal_only(state),
    };
    visitor.visit_expression(expr);
    visitor.exits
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

struct ExprEvalVisitor<'a, 'b> {
    analyzer: &'b mut Analyzer<'a>,
    exits: ExitStates,
}

impl<'a> Visit<'a> for ExprEvalVisitor<'a, '_> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let exits = std::mem::take(&mut self.exits);
        self.exits = eval_after(exits, |s| eval_call(self.analyzer, call, s));
    }

    fn visit_assignment_expression(&mut self, assign: &AssignmentExpression<'a>) {
        self.visit_expression(&assign.right);
        if let Some(cur) = self.exits.normal.as_mut() {
            if let AssignmentTarget::AssignmentTargetIdentifier(id) = &assign.left {
                self.analyzer.reassign_binding(id.name.as_str(), cur);
            }
        }
        walk::walk_assignment_target(self, &assign.left);
    }

    fn visit_conditional_expression(&mut self, cond: &ConditionalExpression<'a>) {
        self.visit_expression(&cond.test);
        let Some(after) = self.exits.normal.take() else {
            return;
        };
        let then_branch = eval_expr(self.analyzer, &cond.consequent, after.clone());
        let else_branch = eval_expr(self.analyzer, &cond.alternate, after);
        self.exits = std::mem::take(&mut self.exits)
            .join(then_branch)
            .join(else_branch);
    }

    fn visit_logical_expression(&mut self, log: &LogicalExpression<'a>) {
        self.visit_expression(&log.left);
        let Some(after) = self.exits.normal.take() else {
            return;
        };
        let right = eval_expr(self.analyzer, &log.right, after.clone());
        self.exits = std::mem::take(&mut self.exits)
            .join(ExitStates::normal_only(after))
            .join(right);
    }

    fn visit_chain_expression(&mut self, chain: &ChainExpression<'a>) {
        let Some(before) = self.exits.normal.take() else {
            return;
        };
        let mut inner = ExprEvalVisitor {
            analyzer: self.analyzer,
            exits: ExitStates::normal_only(before.clone()),
        };
        walk::walk_chain_expression(&mut inner, chain);
        self.exits = std::mem::take(&mut self.exits)
            .join(ExitStates::normal_only(before))
            .join(inner.exits);
    }

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        eval_arrow(self.analyzer, arrow, None);
    }

    fn visit_function(&mut self, func: &Function<'a>, _flags: oxc_syntax::scope::ScopeFlags) {
        eval_function(self.analyzer, func, None);
    }

    fn visit_static_block(&mut self, block: &StaticBlock<'a>) {
        self.analyzer.analyze_body(&block.body, None);
    }
}

pub(super) fn eval_unknown_stmt<'a>(
    analyzer: &mut Analyzer<'a>,
    stmt: &Statement<'a>,
    mut state: FlowState,
) -> ExitStates {
    let mut visitor = UnknownStmtVisitor {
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

struct UnknownStmtVisitor<'a, 'b> {
    analyzer: &'b mut Analyzer<'a>,
    state: &'b FlowState,
    touched_tx: bool,
}

impl<'a> Visit<'a> for UnknownStmtVisitor<'a, '_> {
    fn visit_function(&mut self, func: &Function<'a>, _flags: oxc_syntax::scope::ScopeFlags) {
        eval_function(self.analyzer, func, None);
    }

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        eval_arrow(self.analyzer, arrow, None);
    }

    fn visit_static_block(&mut self, block: &StaticBlock<'a>) {
        self.analyzer.analyze_body(&block.body, None);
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
