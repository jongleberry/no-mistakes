use super::super::facts::{ExprFact, FnId};
use super::body::ExtractCtx;
use super::callee::{resolve_target, static_member_name, unwrap_expr};
use oxc_ast::ast::{Argument, CallExpression, Expression};

const STRING_TRANSFORMS: &[&str] = &[
    "replace",
    "replaceAll",
    "slice",
    "substring",
    "substr",
    "toLowerCase",
    "toUpperCase",
    "trim",
    "trimStart",
    "trimEnd",
    "concat",
    "padStart",
    "padEnd",
    "toString",
];

impl ExtractCtx<'_, '_> {
    pub(super) fn call_expr_fact(&mut self, fn_id: FnId, call: &CallExpression<'_>) -> ExprFact {
        if let Some(member) = unwrap_expr(&call.callee).as_member_expression() {
            if let Some(method) = static_member_name(member) {
                if STRING_TRANSFORMS.contains(&method.as_str()) {
                    let mut parts = vec![self.expr_fact(fn_id, member.object())];
                    if method == "concat" {
                        parts.extend(
                            call.arguments
                                .iter()
                                .filter_map(Argument::as_expression)
                                .map(|expr| self.expr_fact(fn_id, expr)),
                        );
                    }
                    if matches!(
                        method.as_str(),
                        "slice" | "substring" | "substr" | "replace" | "replaceAll"
                    ) {
                        return ExprFact::Conditional(vec![
                            ExprFact::Derived(parts),
                            ExprFact::Unknown,
                        ]);
                    }
                    return ExprFact::Derived(parts);
                }
            }
        }
        if let Expression::Identifier(id) = unwrap_expr(&call.callee) {
            if self
                .scoping
                .get_reference(id.reference_id())
                .symbol_id()
                .is_none()
                && id.name == "String"
            {
                let args = call
                    .arguments
                    .first()
                    .and_then(Argument::as_expression)
                    .into_iter()
                    .map(|expr| self.expr_fact(fn_id, expr))
                    .collect();
                return ExprFact::Derived(args);
            }
        }
        let target = match unwrap_expr(&call.callee) {
            Expression::ArrowFunctionExpression(arrow) => Some(
                super::super::facts::Target::Immediate(self.extract_arrow(fn_id, arrow, None)),
            ),
            Expression::FunctionExpression(func) => Some(super::super::facts::Target::Immediate(
                self.extract_fn_expr(fn_id, func, None),
            )),
            other => resolve_target(other, self.facts, self.scoping, self.local_aliases),
        };
        let mut args = Vec::new();
        let mut spread = None;
        for arg in &call.arguments {
            if let Some(expr) = arg.as_expression() {
                args.push(self.expr_fact(fn_id, expr));
            } else {
                spread.get_or_insert(args.len());
                if let Argument::SpreadElement(item) = arg {
                    args.push(self.expr_fact(fn_id, &item.argument));
                }
            }
        }
        let Some(target) = target else {
            args.push(self.expr_fact(fn_id, &call.callee));
            return ExprFact::Opaque(args);
        };
        ExprFact::Call {
            callee: target,
            args,
            spread,
            line: call.span.start as usize,
        }
    }
}
