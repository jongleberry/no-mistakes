use super::literals::unwrap_ast;
use crate::flow_index::FlowIndex;
use oxc_ast::ast::{Expression, Statement};
use oxc_span::Span;
use oxc_syntax::operator::{BinaryOperator, LogicalOperator, UpdateOperator};

pub(super) fn exits(stmt: &Statement<'_>) -> bool {
    match stmt {
        Statement::BreakStatement(b) => b.label.is_none(),
        Statement::ReturnStatement(_) => true,
        Statement::BlockStatement(block) => block.body.last().is_some_and(exits),
        _ => false,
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

pub(super) fn cap(expr: &Expression<'_>, exit: bool) -> bool {
    match unwrap_ast(expr) {
        Expression::LogicalExpression(logical)
            if logical.operator
                == if exit {
                    LogicalOperator::Or
                } else {
                    LogicalOperator::And
                } =>
        {
            cap(&logical.left, exit) || cap(&logical.right, exit)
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
                && matches!(
                    unwrap_ast(&test.right),
                    Expression::NumericLiteral(_) | Expression::Identifier(_)
                )
        }
        _ => false,
    }
}

impl FlowIndex {
    pub(super) fn start_loop(
        &mut self,
        span: Span,
        test: Option<&Expression<'_>>,
        update: Option<&Expression<'_>>,
    ) -> Option<usize> {
        let key = span.start as usize;
        let scope = self.loops.entry(key).or_default();
        if let Some(expr) = test.map(unwrap_ast) {
            scope.bounded = cap(expr, false) || update.is_some_and(|step| counted(expr, step));
            scope.retry = matches!(expr, Expression::BinaryExpression(b) if counter(&b.left) == Some("retry"));
            scope.cursor = matches!(expr, Expression::Identifier(id) if matches!(id.name.as_str(), "cursor" | "nextKey" | "lastKey" | "ExclusiveStartKey" | "LastEvaluatedKey"));
        }
        self.current.replace(key)
    }
}

fn counted(test: &Expression<'_>, update: &Expression<'_>) -> bool {
    let (Expression::BinaryExpression(test), Expression::UpdateExpression(step)) = (test, update)
    else {
        return false;
    };
    let Expression::Identifier(counter) = &test.left else {
        return false;
    };
    step.operator == UpdateOperator::Increment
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
