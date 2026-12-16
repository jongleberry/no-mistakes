use super::{BranchSnapshot, Expression, TsCollector};
use crate::ts::literals::unwrap_ast;
use oxc_ast_visit::Visit;
use oxc_syntax::operator::{AssignmentOperator, LogicalOperator, UnaryOperator};

type Outcome = Option<BranchSnapshot>;

fn union(a: Outcome, b: Outcome) -> Outcome {
    match (a, b) {
        (Some(mut left), Some(right)) => {
            left.join_with(right);
            Some(left)
        }
        (a, b) => a.or(b),
    }
}

impl<'a> TsCollector<'a> {
    fn on_path(&mut self, state: Outcome, expr: &Expression<'a>) -> (Outcome, Outcome) {
        let Some(state) = state else {
            return (None, None);
        };
        self.swap_snapshot(state);
        self.do_test(expr)
    }

    // Return the bindings on truthy and falsy paths separately. Only falsy
    // outcomes fall through the loop, even when the RHS changes a command.
    pub(in crate::ts) fn do_test(&mut self, test: &Expression<'a>) -> (Outcome, Outcome) {
        let test = unwrap_ast(test);
        match test {
            Expression::ConditionalExpression(expr) => {
                let (yes, no) = self.do_test(&expr.test);
                let (a, b) = self.on_path(yes, &expr.consequent);
                let (c, d) = self.on_path(no, &expr.alternate);
                (union(a, c), union(b, d))
            }
            Expression::LogicalExpression(expr) if expr.operator == LogicalOperator::Coalesce => {
                let (yes, no) = self.do_test(&expr.left);
                match unwrap_ast(&expr.left) {
                    Expression::NullLiteral(_) => self.on_path(no, &expr.right),
                    e if e.is_literal() => (yes, no),
                    _ => {
                        // A falsy left value may be non-nullish and skip the RHS.
                        let (a, b) = self.on_path(no.clone(), &expr.right);
                        (union(yes, a), union(no, b))
                    }
                }
            }
            Expression::LogicalExpression(expr) => {
                let (yes, no) = self.do_test(&expr.left);
                let and = expr.operator == LogicalOperator::And;
                let (run, skip) = if and { (yes, no) } else { (no, yes) };
                let (right_yes, right_no) = self.on_path(run, &expr.right);
                if and {
                    (right_yes, union(skip, right_no))
                } else {
                    (union(skip, right_yes), right_no)
                }
            }
            Expression::UnaryExpression(expr) if expr.operator == UnaryOperator::LogicalNot => {
                let (yes, no) = self.do_test(&expr.argument);
                (no, yes)
            }
            Expression::SequenceExpression(expr) => {
                let (last, prefix) = expr.expressions.split_last().expect("sequence");
                for item in prefix {
                    let (yes, no) = self.do_test(item);
                    self.swap_snapshot(union(yes, no).expect("sequence outcome"));
                }
                self.do_test(last)
            }
            _ => {
                self.visit_expression(test);
                let state = self.snapshot_scopes();
                match truth(test) {
                    Some(true) => (Some(state), None),
                    Some(false) => (None, Some(state)),
                    None => (Some(state.clone()), Some(state)),
                }
            }
        }
    }
}

fn truth(expr: &Expression<'_>) -> Option<bool> {
    match unwrap_ast(expr) {
        Expression::NullLiteral(_) => Some(false),
        Expression::BooleanLiteral(b) => Some(b.value),
        Expression::NewExpression(_) => Some(true),
        Expression::AssignmentExpression(a) if a.operator == AssignmentOperator::Assign => {
            truth(&a.right)
        }
        _ => None,
    }
}
