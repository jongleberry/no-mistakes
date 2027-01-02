//! Function/argument callback extraction into `ArgFact`.

use super::super::facts::{ArgFact, ExprFact, FnId};
use super::body::ExtractCtx;
use super::callee::unwrap_expr;
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, Expression, ObjectMethodKind, ObjectPropertyKind,
};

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

    pub(super) fn container_fact(&mut self, id: FnId, expr: &Expression<'_>) -> ExprFact {
        let mut props = Vec::new();
        let mut opaque = false;
        match unwrap_expr(expr) {
            Expression::ObjectExpression(obj) => {
                for prop in &obj.properties {
                    let (key, value) = match prop {
                        ObjectPropertyKind::ObjectProperty(pair) => {
                            (&pair.key, self.expr_fact(id, &pair.value))
                        }
                        ObjectPropertyKind::SpreadProperty(spread) => {
                            opaque = true;
                            props.push((String::new(), self.expr_fact(id, &spread.argument)));
                            continue;
                        }
                        ObjectPropertyKind::MethodProperty(method) => {
                            opaque |= method.kind != ObjectMethodKind::Method;
                            (
                                &method.key,
                                ExprFact::FnRef(self.extract_fn_expr(id, &method.value, None)),
                            )
                        }
                    };
                    let name = key
                        .static_name()
                        .and_then(|s| s.as_str().map(str::to_owned));
                    opaque |= name.is_none();
                    props.push((name.unwrap_or_default(), value));
                }
            }
            Expression::ArrayExpression(arr) => {
                for (idx, elem) in arr.elements.iter().enumerate() {
                    let value = match elem {
                        ArrayExpressionElement::SpreadElement(spread) => {
                            opaque = true;
                            self.expr_fact(id, &spread.argument)
                        }
                        _ => elem
                            .as_expression()
                            .map_or(ExprFact::Undefined, |value| self.expr_fact(id, value)),
                    };
                    props.push((idx.to_string(), value));
                }
            }
            _ => return ExprFact::Unknown,
        }
        if opaque {
            ExprFact::OpaqueContainer(Box::new(ExprFact::Opaque(
                props.into_iter().map(|(_, value)| value).collect(),
            )))
        } else {
            ExprFact::Object(props)
        }
    }
}
