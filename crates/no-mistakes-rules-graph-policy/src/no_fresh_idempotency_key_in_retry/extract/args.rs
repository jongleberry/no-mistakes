//! Function/argument callback extraction into `ArgFact`.

use super::super::facts::{ArgFact, FnId};
use super::body::ExtractCtx;
use super::callee::unwrap_expr;
use oxc_ast::ast::{Argument, Expression, ObjectExpression, ObjectPropertyKind};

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
                Some(Expression::ObjectExpression(obj)) => self.object_arg_fact(fn_id, obj),
                Some(other) => ArgFact::Expr(self.expr_fact(fn_id, other)),
                None => ArgFact::Missing,
            },
        }
    }

    fn object_arg_fact(&mut self, fn_id: FnId, obj: &ObjectExpression<'_>) -> ArgFact {
        let mut props = Vec::new();
        for prop in &obj.properties {
            match prop {
                ObjectPropertyKind::ObjectProperty(pair) => {
                    let Some(key) = pair
                        .key
                        .static_name()
                        .and_then(|name| name.as_str().map(str::to_owned))
                    else {
                        return ArgFact::OpaqueObject;
                    };
                    let value = match unwrap_expr(&pair.value) {
                        Expression::ArrowFunctionExpression(arrow) => {
                            ArgFact::Callback(self.extract_arrow(fn_id, arrow, None))
                        }
                        Expression::FunctionExpression(func) => {
                            ArgFact::Callback(self.extract_fn_expr(fn_id, func, None))
                        }
                        _ => ArgFact::Expr(self.expr_fact(fn_id, &pair.value)),
                    };
                    props.push((key, value));
                }
                ObjectPropertyKind::SpreadProperty(_) => return ArgFact::OpaqueObject,
                ObjectPropertyKind::MethodProperty(method) => {
                    if method.kind != oxc_ast::ast::ObjectMethodKind::Method {
                        return ArgFact::OpaqueObject;
                    }
                    let Some(key) = method
                        .key
                        .static_name()
                        .and_then(|name| name.as_str().map(str::to_owned))
                    else {
                        return ArgFact::OpaqueObject;
                    };
                    let child = self.extract_fn_expr(fn_id, &method.value, None);
                    props.push((key, ArgFact::Callback(child)));
                }
            }
        }
        ArgFact::Object(props)
    }
}
