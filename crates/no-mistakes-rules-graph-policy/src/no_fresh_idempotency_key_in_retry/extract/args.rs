//! Function/argument callback extraction into `ArgFact`.

use super::super::facts::{ArgFact, FnId};
use super::body::ExtractCtx;
use super::callee::unwrap_expr;
use oxc_ast::ast::{Argument, Expression};

impl ExtractCtx<'_, '_> {
    pub(super) fn arg_fact(&mut self, fn_id: FnId, arg: &Argument<'_>) -> ArgFact {
        match arg {
            Argument::SpreadElement(spread) => {
                ArgFact::Spread(self.expr_fact(fn_id, &spread.argument))
            }
            _ => match arg.as_expression().map(unwrap_expr) {
                Some(Expression::ArrowFunctionExpression(arrow)) => {
                    ArgFact::Callback(self.extract_arrow(fn_id, arrow, None))
                }
                Some(Expression::FunctionExpression(func)) => {
                    ArgFact::Callback(self.extract_fn_expr(fn_id, func, None))
                }
                Some(whole @ Expression::ConditionalExpression(cond)) => {
                    let mut cbs = Vec::new();
                    for branch in [&cond.consequent, &cond.alternate] {
                        match unwrap_expr(branch) {
                            Expression::ArrowFunctionExpression(arrow) => {
                                cbs.push(self.extract_arrow(fn_id, arrow, None));
                            }
                            Expression::FunctionExpression(func) => {
                                cbs.push(self.extract_fn_expr(fn_id, func, None));
                            }
                            _ => return ArgFact::Expr(self.expr_fact(fn_id, whole)),
                        }
                    }
                    ArgFact::ConditionalCallbacks(cbs)
                }
                Some(other) => ArgFact::Expr(self.expr_fact(fn_id, other)),
                None => ArgFact::Missing,
            },
        }
    }
}
