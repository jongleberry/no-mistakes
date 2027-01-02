//! Expression conversion into compact `ExprFact` records.

use super::super::facts::{ExprFact, FnId, SymId};
use super::body::ExtractCtx;
use super::callee::{resolve_target, unwrap_expr};
use oxc_ast::ast::{BinaryOperator, ChainElement, Expression, LogicalOperator};

impl ExtractCtx<'_, '_> {
    pub(super) fn expr_fact(&mut self, fn_id: FnId, raw: &Expression<'_>) -> ExprFact {
        let expr = unwrap_expr(raw);
        match expr {
            Expression::NullLiteral(_) => ExprFact::Null,
            Expression::StringLiteral(_)
            | Expression::NumericLiteral(_)
            | Expression::BooleanLiteral(_) => ExprFact::Defined,
            Expression::ObjectExpression(_) | Expression::ArrayExpression(_) => {
                self.container_fact(fn_id, expr)
            }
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
                let items = tpl
                    .expressions
                    .iter()
                    .map(|inner| self.expr_fact(fn_id, inner))
                    .collect();
                ExprFact::Derived(items)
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
                LogicalOperator::And => ExprFact::Conditional(vec![
                    ExprFact::Unknown,
                    self.expr_fact(fn_id, &logic.right),
                ]),
            },
            Expression::ArrowFunctionExpression(arrow) => {
                ExprFact::FnRef(self.extract_arrow(fn_id, arrow, None))
            }
            Expression::FunctionExpression(func) => {
                ExprFact::FnRef(self.extract_fn_expr(fn_id, func, None))
            }
            Expression::AwaitExpression(await_e) => self.expr_fact(fn_id, &await_e.argument),
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::CallExpression(call) => {
                    ExprFact::Conditional(vec![ExprFact::Unknown, self.call_expr_fact(fn_id, call)])
                }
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
                captured: self.is_captured(sym),
                offset: obj.span.start,
            })
    }

    fn ident_expr_fact(&self, id: &oxc_ast::ast::IdentifierReference<'_>) -> ExprFact {
        let Some(sym) = self.scoping.get_reference(id.reference_id()).symbol_id() else {
            return if id.name == "undefined" {
                ExprFact::Undefined
            } else {
                ExprFact::Unknown
            };
        };
        let sym_id = sym.index() as SymId;
        if let Some(target) = self.local_aliases.get(&sym_id) {
            if !matches!(target, super::super::facts::Target::Local(id) if !self.facts.local_fns.contains_key(id))
            {
                return ExprFact::TargetRef(target.clone());
            }
        }
        if let Some((specifier, imported)) = self.facts.imports.get(id.name.as_str()) {
            if self.scoping.symbol_scope_id(sym) == self.scoping.root_scope_id() {
                return ExprFact::TargetRef(super::callee::target_from_import(
                    specifier,
                    imported,
                    vec![],
                ));
            }
        }
        ExprFact::Binding {
            symbol: sym_id,
            prop: None,
            captured: self.is_captured(sym),
            offset: id.span.start,
        }
    }
}
