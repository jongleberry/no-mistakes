mod counted_update;

use super::literals::unwrap_ast;
use crate::flow_index::FlowIndex;
use oxc_ast::ast::{Expression, ForStatement, Statement};
use oxc_ast_visit::Visit;
use oxc_span::GetSpan;
use oxc_syntax::operator::{BinaryOperator, LogicalOperator, UpdateOperator};

impl FlowIndex {
    fn terminal(&self, stmt: &Statement<'_>) -> bool {
        match stmt {
            Statement::IfStatement(i) => {
                self.terminal(&i.consequent)
                    && i.alternate.as_ref().is_some_and(|stmt| self.terminal(stmt))
            }
            Statement::BlockStatement(b) => b.body.last().is_some_and(|stmt| self.terminal(stmt)),
            Statement::ContinueStatement(_) | Statement::ThrowStatement(_) => true,
            _ => self.exits(stmt, true),
        }
    }
}
fn counter(expr: &Expression<'_>) -> Option<&'static str> {
    let id = match unwrap_ast(expr) {
        Expression::Identifier(id) => id.name.as_str(),
        Expression::UpdateExpression(update) => update.argument.get_identifier_name()?,
        _ => return None,
    };
    match id {
        "attempt" | "attempts" | "retries" | "retryCount" => Some("retry"),
        "page" | "pages" | "pageCount" => Some("page"),
        _ => None,
    }
}

fn cap(expr: &Expression<'_>, exit: bool, advances: &impl Fn(&str, bool) -> bool) -> bool {
    match unwrap_ast(expr) {
        Expression::LogicalExpression(logical)
            if logical.operator
                == if exit {
                    LogicalOperator::Or
                } else {
                    LogicalOperator::And
                } =>
        {
            cap(&logical.left, exit, advances) || cap(&logical.right, exit, advances)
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
                && counter(&test.left).is_some()
                && match unwrap_ast(&test.left) {
                    Expression::Identifier(id) => advances(id.name.as_str(), false),
                    other => increment(other).is_some_and(|id| advances(id, true)),
                }
                && matches!(
                    unwrap_ast(&test.right),
                    Expression::NumericLiteral(_) | Expression::Identifier(_)
                )
        }
        _ => false,
    }
}

fn increment<'a>(expr: &'a Expression<'_>) -> Option<&'a str> {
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
    pub(super) fn counted_loop<'a>(&mut self, stmt: &ForStatement<'a>) {
        self.push();
        if let Some(init) = &stmt.init {
            self.visit_for_statement_init(init);
        }
        let outer = self.enter_loop(stmt.span.start as usize);
        if let Some(test) = &stmt.test {
            self.visit_expression(test);
        }
        self.visit_statement(&stmt.body);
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
        self.finish_loop(&stmt.body, stmt.test.as_ref(), stmt.update.as_ref());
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
    ) {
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
        let bounded = test.is_some_and(|test| {
            cap(test, false, &advances) || update.is_some_and(|step| counted(test, step, scope))
        }) || statements.iter().any(|stmt| {
            matches!(stmt, Statement::IfStatement(branch)
                if branch.consequent.span().end as usize <= end && self.exits(&branch.consequent, false) && cap(&branch.test,true,&advances))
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
            scope.retry |= matches!(test.map(unwrap_ast), Some(Expression::BinaryExpression(b)) if counter(&b.left) == Some("retry"));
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

fn counted(
    test: &Expression<'_>,
    update: &Expression<'_>,
    scope: &crate::flow_index::Loop,
) -> bool {
    let (Expression::BinaryExpression(test), Expression::UpdateExpression(step)) = (test, update)
    else {
        return false;
    };
    let Expression::Identifier(counter) = &test.left else {
        return false;
    };
    scope.single_write(counter.name.as_str())
        && step.operator == UpdateOperator::Increment
        && step.argument.get_identifier_name() == Some(counter.name.as_str())
        && matches!(
            test.operator,
            BinaryOperator::LessThan | BinaryOperator::LessEqualThan
        )
        && matches!(
            test.right,
            Expression::NumericLiteral(_) | Expression::Identifier(_)
        )
}
