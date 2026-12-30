mod counted_update;

use super::literals::unwrap_ast;
use crate::flow_index::{FlowIndex, Loop};
use oxc_ast::ast::{Expression, ForStatement, Statement};
use oxc_ast_visit::Visit;
use oxc_span::GetSpan;
use oxc_syntax::operator::{BinaryOperator, LogicalOperator, UpdateOperator};

/// A loop is a retry loop when its whole condition compares a counter of one of
/// these names. `items && attempts < 5` does not make it one.
fn counts_retries(expr: &Expression<'_>) -> bool {
    let id = match unwrap_ast(expr) {
        Expression::Identifier(id) => Some(id.name.as_str()),
        Expression::UpdateExpression(update) => update.argument.get_identifier_name(),
        _ => None,
    };
    matches!(id, Some("attempt" | "attempts" | "retries" | "retryCount"))
}

fn cap(
    expr: &Expression<'_>,
    exit: bool,
    scope: &Loop,
    advances: &impl Fn(&str, bool) -> bool,
) -> bool {
    match unwrap_ast(expr) {
        Expression::LogicalExpression(logical)
            if logical.operator
                == if exit {
                    LogicalOperator::Or
                } else {
                    LogicalOperator::And
                } =>
        {
            cap(&logical.left, exit, scope, advances) || cap(&logical.right, exit, scope, advances)
        }
        Expression::BinaryExpression(test) => {
            let direction = if exit {
                matches!(
                    test.operator,
                    BinaryOperator::GreaterEqualThan | BinaryOperator::GreaterThan
                )
            } else {
                matches!(
                    test.operator,
                    BinaryOperator::LessThan | BinaryOperator::LessEqualThan
                )
            };
            direction
                && match unwrap_ast(&test.left) {
                    Expression::Identifier(id) => advances(id.name.as_str(), false),
                    other => increment(other).is_some_and(|id| advances(id, true)),
                }
                && match unwrap_ast(&test.right) {
                    Expression::NumericLiteral(_) => true,
                    Expression::Identifier(limit) => scope.keeps(limit.name.as_str()),
                    _ => false,
                }
        }
        _ => false,
    }
}

pub(super) fn increment<'a>(expr: &'a Expression<'_>) -> Option<&'a str> {
    match expr {
        Expression::UpdateExpression(step) if step.operator == UpdateOperator::Increment => {
            step.argument.get_identifier_name()
        }
        Expression::AssignmentExpression(step)
            if step.operator == oxc_syntax::operator::AssignmentOperator::Addition
                && matches!(&step.right, Expression::NumericLiteral(n) if n.value > 0.0) =>
        {
            step.left.get_identifier_name()
        }
        _ => None,
    }
}

impl FlowIndex {
    pub(super) fn counted_loop(&mut self, stmt: &ForStatement<'_>) {
        self.push();
        if let Some(init) = &stmt.init {
            self.visit_for_statement_init(init);
        }
        let outer = self.enter_loop(stmt.span.start as usize);
        self.visit_guarded_loop_body(stmt);
        match self.merge_loop_continues() {
            Some(merged) => {
                self.mutations = merged.mutations;
                self.cursor_flow.keys = merged.keys;
                self.cursor_flow.live = true;
            }
            None => self.cursor_flow.live = false,
        }
        if let Some(update) = &stmt.update {
            if let Some(paths) = self.batch_paths() {
                // The update also runs after continue.
                if can_replay_update(unwrap_ast(update)) {
                    paths.live.append(&mut paths.continuing);
                } else {
                    paths.unproven_update = !paths.live.is_empty() || !paths.continuing.is_empty();
                }
            }
            self.with_cleanup(stmt.span, |flow| flow.visit_expression(update));
        }
        if self.cursor_flow.live {
            let state = self.snapshot_cursor();
            self.finish_loop_back_edge(stmt.span, &stmt.body, stmt.test.as_ref(), state, true);
        }
        self.finish_loop(&stmt.body, stmt.test.as_ref(), stmt.update.as_ref(), false);
        self.record_counted_update(stmt);
        self.pop();
        self.complete_child(false, None);
        self.current = outer;
    }

    // Only direct statements before the first continue must run on every retry.
    pub(super) fn finish_loop(
        &mut self,
        body: &Statement<'_>,
        test: Option<&Expression<'_>>,
        update: Option<&Expression<'_>>,
        keep_fallthrough: bool,
    ) {
        if keep_fallthrough {
            if let Some(merged) = self.merge_loop_continues() {
                self.mutations = merged.mutations;
                self.cursor_flow.keys = merged.keys;
                self.cursor_flow.live = true;
            }
        }
        self.install_loop_exits(body.span(), keep_fallthrough);
        let Some(scope) = self.current.and_then(|key| self.loops.get(&key)) else {
            return;
        };
        let end = scope.first_continue.unwrap_or(usize::MAX);
        let statements = match body {
            Statement::BlockStatement(block) => block.body.as_slice(),
            stmt => std::slice::from_ref(stmt),
        };
        let prefix = statements
            .iter()
            .take_while(|s| (s.span().end as usize) <= end);
        let advances = |id: &str, inline: bool| {
            if !scope.single_write(id) {
                return false;
            }
            inline
                || update.and_then(increment) == Some(id)
                || prefix.clone().any(|stmt| {
                    matches!(stmt,
                Statement::ExpressionStatement(e) if increment(&e.expression) == Some(id))
                })
        };
        let bounded = test.is_some_and(|test| cap(test, false, scope, &advances))
            || statements.iter().any(|stmt| {
                matches!(stmt, Statement::IfStatement(branch)
                if branch.consequent.span().end as usize <= end && self.exits(&branch.consequent, false) && cap(&branch.test, true, scope, &advances))
            });
        let terminal = statements.last().is_some_and(|last| self.terminal(last));
        let delayed = |edge| super::retry_paths::delayed(body, edge, &|e| self.timers.awaited(e));
        let backoff = (!terminal || !scope.carried.is_empty())
            && (terminal || delayed(usize::MAX))
            && scope.carried.iter().all(|(edge, _)| delayed(*edge));
        if let Some(scope) = self.active() {
            scope.terminal = terminal;
            scope.bounded = bounded;
            scope.backoff = backoff;
            scope.retry |= matches!(test.map(unwrap_ast), Some(Expression::BinaryExpression(b)) if counts_retries(&b.left));
        }
    }
}

fn can_replay_update(expr: &Expression<'_>) -> bool {
    match expr {
        Expression::AssignmentExpression(a) if a.operator.is_assign() => {
            a.left.get_identifier_name().is_some()
                && match unwrap_ast(&a.right) {
                    Expression::StaticMemberExpression(m) => {
                        unwrap_ast(&m.object).is_identifier_reference()
                    }
                    source => source.is_literal() || source.is_identifier_reference(),
                }
        }
        _ => increment(expr).is_some(),
    }
}
