use super::unwrap_ast;
use crate::flow_index::{CountedUpdate, FlowIndex, Loop, Request};
use oxc_ast::ast::{Expression, ForStatement, ForStatementInit};
use oxc_syntax::operator::{AssignmentOperator, BinaryOperator, LogicalOperator};

impl FlowIndex {
    pub(super) fn record_counted_update(&mut self, stmt: &ForStatement<'_>) {
        let Some(Expression::AssignmentExpression(update)) = stmt.update.as_ref().map(unwrap_ast)
        else {
            return;
        };
        let Some(target) = update.left.get_identifier_name() else {
            return;
        };
        let request = self.request(target);
        let replacement = unwrap_ast(&update.right);
        let Some(scope) = self.current.and_then(|key| self.loops.get(&key)) else {
            return;
        };

        if !scope.may_repeat() {
            return;
        }

        // Only descend through the left side of &&. An earlier test could
        // assign the request again before the guard reads it.
        let exits = update.operator == AssignmentOperator::Assign
            && (matches!(replacement, Expression::NullLiteral(_))
                || matches!(replacement, Expression::BooleanLiteral(value) if !value.value))
            && stmt
                .test
                .as_ref()
                .is_some_and(|test| starts_with_guard(test, target));
        let restores_original = matches!(replacement, Expression::Identifier(original)
            if update.operator == AssignmentOperator::Assign
                && matches_original(stmt, scope, &request, self.request(original.name.as_str())))
            && another_iteration(stmt, scope, target);
        if let Some(scope) = self.active() {
            scope.exits_after_update = exits;
            scope.counted_update = Some(CountedUpdate {
                request,
                restores_original,
            });
        }
    }
}

fn starts_with_guard(test: &Expression<'_>, target: &str) -> bool {
    match unwrap_ast(test) {
        Expression::Identifier(id) => id.name == target,
        Expression::LogicalExpression(expr) if expr.operator == LogicalOperator::And => {
            starts_with_guard(&expr.left, target)
        }
        _ => false,
    }
}

fn matches_original(
    stmt: &ForStatement<'_>,
    scope: &Loop,
    request: &Request,
    original: Request,
) -> bool {
    let Some(ForStatementInit::VariableDeclaration(init)) = &stmt.init else {
        return false;
    };
    original != *request
        && !scope.writes.contains_key(&original)
        && !scope.untracked_writes.contains(&original)
        && init.declarations.iter().any(|decl| {
            decl.id.get_binding_identifier().is_some_and(|id| {
                request.1 == Some(id.span.start as usize)
                    && matches!(decl.init.as_ref().map(unwrap_ast), Some(Expression::Identifier(value)) if value.name == original.0.as_str())
            })
        })
}

// A restored request passes its guard whenever the first send was possible.
// For the counted form, show that the unchanged counter also permits a retry.
fn another_iteration(stmt: &ForStatement<'_>, scope: &Loop, target: &str) -> bool {
    let Some(Expression::LogicalExpression(test)) = stmt.test.as_ref().map(unwrap_ast) else {
        return false;
    };
    if test.operator != LogicalOperator::And
        || !matches!(unwrap_ast(&test.left), Expression::Identifier(id) if id.name == target)
    {
        return false;
    }
    let Expression::BinaryExpression(bound) = unwrap_ast(&test.right) else {
        return false;
    };
    let (Expression::UpdateExpression(step), Expression::NumericLiteral(limit)) =
        (unwrap_ast(&bound.left), unwrap_ast(&bound.right))
    else {
        return false;
    };
    let (Some(counter), Some(ForStatementInit::VariableDeclaration(init))) =
        (super::increment(&bound.left), &stmt.init)
    else {
        return false;
    };
    scope.single_write(counter)
        && init.declarations.iter().any(|decl| {
            decl.id.get_binding_identifier().is_some_and(|id| id.name == counter)
                && matches!(decl.init.as_ref().map(unwrap_ast), Some(Expression::NumericLiteral(start))
                    if can_retest(start.value + if step.prefix { 2.0 } else { 1.0 }, limit.value, bound.operator))
        })
}

fn can_retest(next: f64, limit: f64, operator: BinaryOperator) -> bool {
    match operator {
        BinaryOperator::LessThan => next < limit,
        BinaryOperator::LessEqualThan => next <= limit,
        _ => false,
    }
}
