//! Calls whose result is dropped or only tested.

use super::body_scan::ModuleScan;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, ChainElement, Expression, UnaryOperator};

impl ModuleScan {
    pub(super) fn call(&mut self, call: &CallExpression<'_>) {
        self.unused_results.insert((call.span.start, call.span.end));
    }

    // Everything that only decides which way to go.
    pub(super) fn condition(&mut self, expr: &Expression<'_>) {
        match unwrap_ts_wrappers(expr) {
            Expression::AwaitExpression(awaited) => self.condition(&awaited.argument),
            Expression::LogicalExpression(logical) => {
                self.condition(&logical.left);
                self.condition(&logical.right);
            }
            Expression::UnaryExpression(unary) => self.condition(&unary.argument),
            Expression::CallExpression(call) => self.call(call),
            Expression::ChainExpression(chain) => self.chain(&chain.expression),
            _ => {}
        }
    }

    // The value of a whole statement.
    pub(super) fn dropped(&mut self, expr: &Expression<'_>) {
        match unwrap_ts_wrappers(expr) {
            Expression::AwaitExpression(awaited) => self.dropped(&awaited.argument),
            Expression::UnaryExpression(unary) if unary.operator == UnaryOperator::Void => {
                self.dropped(&unary.argument);
            }
            Expression::LogicalExpression(logical)
                if logical.operator == oxc_ast::ast::LogicalOperator::And =>
            {
                self.condition(&logical.left);
                self.dropped(&logical.right);
            }
            Expression::ConditionalExpression(choice) => {
                self.dropped(&choice.consequent);
                self.dropped(&choice.alternate);
            }
            Expression::CallExpression(call) => self.call(call),
            Expression::ChainExpression(chain) => self.chain(&chain.expression),
            _ => {}
        }
    }

    fn chain(&mut self, element: &ChainElement<'_>) {
        if let ChainElement::CallExpression(call) = element {
            self.call(call);
        }
    }
}
