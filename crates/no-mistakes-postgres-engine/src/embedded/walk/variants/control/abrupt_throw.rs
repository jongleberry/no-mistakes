use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrayExpressionElement, ArrowFunctionExpression, AwaitExpression, CallExpression, Expression,
    Function, NewExpression, ObjectPropertyKind, Statement, ThrowStatement, TryStatement,
    UnaryOperator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;

fn is_plain_literal(expr: &Expression<'_>) -> bool {
    matches!(
        unwrap_ts_wrappers(expr),
        Expression::BooleanLiteral(_)
            | Expression::NullLiteral(_)
            | Expression::NumericLiteral(_)
            | Expression::BigIntLiteral(_)
            | Expression::StringLiteral(_)
            | Expression::RegExpLiteral(_)
    )
}

pub(super) fn return_expr_can_throw(expr: &Expression<'_>) -> bool {
    match unwrap_ts_wrappers(expr) {
        expr if is_plain_literal(expr) => false,
        Expression::Identifier(_) => false,
        Expression::TemplateLiteral(template) => !template.expressions.is_empty(),
        Expression::UnaryExpression(unary) => match unary.operator {
            UnaryOperator::UnaryNegation | UnaryOperator::BitwiseNot => {
                !is_plain_literal(&unary.argument)
            }
            UnaryOperator::UnaryPlus => {
                !is_plain_literal(&unary.argument)
                    || matches!(
                        unwrap_ts_wrappers(&unary.argument),
                        Expression::BigIntLiteral(_)
                    )
            }
            UnaryOperator::LogicalNot | UnaryOperator::Typeof | UnaryOperator::Void => {
                return_expr_can_throw(&unary.argument)
            }
            _ => true,
        },
        Expression::ArrayExpression(array) => array.elements.iter().any(|el| match el {
            ArrayExpressionElement::Elision(_) => false,
            ArrayExpressionElement::SpreadElement(_) => true,
            other => other.as_expression().is_none_or(return_expr_can_throw),
        }),
        Expression::ObjectExpression(object) => object.properties.iter().any(|prop| match prop {
            ObjectPropertyKind::SpreadProperty(_) => true,
            ObjectPropertyKind::ObjectProperty(prop) => {
                prop.key.static_name().is_none() || return_expr_can_throw(&prop.value)
            }
            ObjectPropertyKind::MethodProperty(prop) => prop.key.static_name().is_none(),
        }),
        _ => true,
    }
}

pub(in crate::embedded::walk::variants) fn statement_throws_after(
    statement: &Statement<'_>,
    after: u32,
) -> bool {
    let mut visitor = ThrowAfter {
        after,
        found: false,
    };
    visitor.visit_statement(statement);
    visitor.found
}

pub(in crate::embedded::walk::variants) fn statements_throws_after(
    statements: &[Statement<'_>],
    after: u32,
) -> bool {
    let mut visitor = ThrowAfter {
        after,
        found: false,
    };
    for statement in statements {
        visitor.visit_statement(statement);
        if visitor.found {
            return true;
        }
    }
    false
}

struct ThrowAfter {
    after: u32,
    found: bool,
}

impl<'a> Visit<'a> for ThrowAfter {
    fn visit_function(&mut self, _: &Function<'a>, _: ScopeFlags) {}

    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}

    fn visit_try_statement(&mut self, stmt: &TryStatement<'a>) {
        if stmt.handler.is_some() {
            if let Some(handler) = &stmt.handler {
                self.visit_catch_clause(handler);
            }
            if let Some(finalizer) = &stmt.finalizer {
                self.visit_block_statement(finalizer);
            }
        } else {
            walk::walk_try_statement(self, stmt);
        }
    }

    fn visit_await_expression(&mut self, expr: &AwaitExpression<'a>) {
        if expr.span.end > self.after {
            self.found = true;
        } else {
            walk::walk_await_expression(self, expr);
        }
    }

    fn visit_call_expression(&mut self, expr: &CallExpression<'a>) {
        if expr.span.end > self.after {
            self.found = true;
        } else {
            walk::walk_call_expression(self, expr);
        }
    }

    fn visit_new_expression(&mut self, expr: &NewExpression<'a>) {
        if expr.span.end > self.after {
            self.found = true;
        } else {
            walk::walk_new_expression(self, expr);
        }
    }

    fn visit_throw_statement(&mut self, stmt: &ThrowStatement<'a>) {
        if stmt.span.end > self.after {
            self.found = true;
        } else {
            walk::walk_throw_statement(self, stmt);
        }
    }
}
