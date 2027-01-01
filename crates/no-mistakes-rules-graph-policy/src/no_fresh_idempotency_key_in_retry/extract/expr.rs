//! Expression conversion into compact `ExprFact` and `ArgFact` records.

use super::super::facts::{ExprFact, FnId, SymId};
use super::body::ExtractCtx;
use super::callee::{resolve_target, static_member_name, unwrap_expr};
use oxc_ast::ast::{
    Argument, BinaryOperator, CallExpression, ChainElement, Expression, LogicalOperator,
};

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
    pub(super) fn expr_fact(&mut self, fn_id: FnId, raw: &Expression<'_>) -> ExprFact {
        let expr = unwrap_expr(raw);
        match expr {
            Expression::CallExpression(call) => self.call_expr_fact(fn_id, call),
            Expression::Identifier(id) => self.ident_expr_fact(id),
            Expression::StaticMemberExpression(member) => {
                self.member_expr_fact(expr, &member.object, member.property.name.as_str())
            }
            Expression::ComputedMemberExpression(comp) => {
                let Expression::StringLiteral(lit) = unwrap_expr(&comp.expression) else {
                    return ExprFact::Unknown;
                };
                let prop = no_mistakes_core::ast::js_literal(lit);
                self.member_expr_fact(expr, &comp.object, prop.as_ref())
            }
            Expression::TemplateLiteral(tpl) => {
                let items: Vec<ExprFact> = tpl
                    .expressions
                    .iter()
                    .map(|inner| self.expr_fact(fn_id, inner))
                    .collect();
                if items.is_empty() {
                    ExprFact::Unknown
                } else {
                    ExprFact::Derived(items)
                }
            }
            Expression::BinaryExpression(bin)
                if matches!(bin.operator, BinaryOperator::Addition) =>
            {
                ExprFact::Derived(vec![
                    self.expr_fact(fn_id, &bin.left),
                    self.expr_fact(fn_id, &bin.right),
                ])
            }
            Expression::ConditionalExpression(cond) => ExprFact::Conditional(vec![
                self.expr_fact(fn_id, &cond.consequent),
                self.expr_fact(fn_id, &cond.alternate),
            ]),
            Expression::LogicalExpression(logic) => match logic.operator {
                LogicalOperator::Coalesce | LogicalOperator::Or => ExprFact::NullishFallback {
                    primary: Box::new(self.expr_fact(fn_id, &logic.left)),
                    fallback: Box::new(self.expr_fact(fn_id, &logic.right)),
                },
                LogicalOperator::And => {
                    ExprFact::Conditional(vec![self.expr_fact(fn_id, &logic.right)])
                }
            },
            Expression::ArrowFunctionExpression(arrow) => {
                ExprFact::FnRef(self.extract_arrow(fn_id, arrow, None))
            }
            Expression::FunctionExpression(func) => {
                ExprFact::FnRef(self.extract_fn_expr(fn_id, func, None))
            }
            Expression::AwaitExpression(await_e) => self.expr_fact(fn_id, &await_e.argument),
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::CallExpression(call) => self.call_expr_fact(fn_id, call),
                _ => ExprFact::Unknown,
            },
            _ => ExprFact::Unknown,
        }
    }

    fn member_expr_fact(
        &self,
        expr: &Expression<'_>,
        object: &Expression<'_>,
        prop: &str,
    ) -> ExprFact {
        if let Some(target) = resolve_target(expr, self.facts, self.scoping, self.local_aliases) {
            return ExprFact::TargetRef(target);
        }
        let Expression::Identifier(obj) = unwrap_expr(object) else {
            return ExprFact::Unknown;
        };
        self.scoping
            .get_reference(obj.reference_id())
            .symbol_id()
            .map_or(ExprFact::Unknown, |sym| ExprFact::Binding {
                symbol: sym.index() as SymId,
                prop: Some(prop.to_owned()),
            })
    }

    fn ident_expr_fact(&self, id: &oxc_ast::ast::IdentifierReference<'_>) -> ExprFact {
        let Some(sym) = self.scoping.get_reference(id.reference_id()).symbol_id() else {
            return ExprFact::Unknown;
        };
        let sym_id = sym.index() as SymId;
        if let Some(target) = self.local_aliases.get(&sym_id) {
            return ExprFact::TargetRef(target.clone());
        }
        ExprFact::Binding {
            symbol: sym_id,
            prop: None,
        }
    }

    fn call_expr_fact(&mut self, fn_id: FnId, call: &CallExpression<'_>) -> ExprFact {
        if let Some(member) = unwrap_expr(&call.callee).as_member_expression() {
            if let Some(method) = static_member_name(member) {
                if STRING_TRANSFORMS.contains(&method.as_str()) {
                    let mut parts = vec![self.expr_fact(fn_id, member.object())];
                    parts.extend(
                        call.arguments
                            .iter()
                            .filter_map(Argument::as_expression)
                            .map(|expr| self.expr_fact(fn_id, expr)),
                    );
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
                    .iter()
                    .filter_map(Argument::as_expression)
                    .map(|expr| self.expr_fact(fn_id, expr))
                    .collect();
                return ExprFact::Derived(args);
            }
        }
        let Some(target) =
            resolve_target(&call.callee, self.facts, self.scoping, self.local_aliases)
        else {
            return ExprFact::Unknown;
        };
        let args = call
            .arguments
            .iter()
            .filter_map(Argument::as_expression)
            .map(|expr| self.expr_fact(fn_id, expr))
            .collect();
        ExprFact::Call {
            callee: target,
            args,
            line: call.span.start as usize,
        }
    }
}
