//! Expression conversion into compact `ExprFact` records.

use super::super::facts::{ExprFact, FnId, SymId};
use super::body::ExtractCtx;
use super::callee::{resolve_target, unwrap_expr};
use oxc_ast::ast::{
    AssignmentExpression, BinaryOperator, ChainElement, ComputedMemberExpression, Expression,
    LogicalOperator,
};

impl ExtractCtx<'_, '_> {
    pub(super) fn expr_fact(&mut self, fn_id: FnId, raw: &Expression<'_>) -> ExprFact {
        let expr = unwrap_expr(raw);
        match expr {
            Expression::AssignmentExpression(assign) => self.assignment_value(fn_id, assign),
            Expression::SequenceExpression(seq) => seq
                .expressions
                .last()
                .map_or(ExprFact::Unknown, |last| self.expr_fact(fn_id, last)),
            Expression::NewExpression(_) => ExprFact::Defined,
            Expression::UnaryExpression(unary)
                if unary.operator == oxc_ast::ast::UnaryOperator::Void =>
            {
                ExprFact::Undefined
            }
            Expression::ObjectExpression(_) | Expression::ArrayExpression(_) => {
                self.container_fact(fn_id, expr)
            }
            Expression::CallExpression(call) => self.call_expr_fact(fn_id, call),
            Expression::Identifier(id) => self.ident_expr_fact(id),
            Expression::StaticMemberExpression(member) => {
                self.member_expr_fact(expr, &member.object, member.property.name.as_str())
            }
            Expression::ComputedMemberExpression(comp) => self.computed_value(fn_id, expr, comp),
            Expression::TaggedTemplateExpression(tagged) => {
                self.tagged_template_fact(fn_id, tagged)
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
            Expression::ChainExpression(chain) => self.chain_value(fn_id, expr, &chain.expression),
            _ => literal_fact(expr),
        }
    }

    fn chain_value(
        &mut self,
        fn_id: FnId,
        expr: &Expression<'_>,
        element: &ChainElement<'_>,
    ) -> ExprFact {
        match element {
            ChainElement::StaticMemberExpression(member) => {
                self.member_expr_fact(expr, &member.object, member.property.name.as_str())
            }
            ChainElement::ComputedMemberExpression(comp) => self.computed_value(fn_id, expr, comp),
            ChainElement::CallExpression(call) => {
                ExprFact::Conditional(vec![ExprFact::Unknown, self.call_expr_fact(fn_id, call)])
            }
            ChainElement::TSNonNullExpression(non_null) => {
                if let Expression::CallExpression(call) = unwrap_expr(&non_null.expression) {
                    ExprFact::Conditional(vec![ExprFact::Unknown, self.call_expr_fact(fn_id, call)])
                } else {
                    self.expr_fact(fn_id, &non_null.expression)
                }
            }
            _ => ExprFact::Unknown,
        }
    }

    fn assignment_value(&mut self, fn_id: FnId, assign: &AssignmentExpression<'_>) -> ExprFact {
        let value = self.expr_fact(fn_id, &assign.right);
        // Compound assignments also depend on the previous value.
        if assign.operator == oxc_ast::ast::AssignmentOperator::Assign {
            value
        } else {
            ExprFact::Opaque(vec![value])
        }
    }

    fn computed_value(
        &mut self,
        fn_id: FnId,
        expr: &Expression<'_>,
        comp: &ComputedMemberExpression<'_>,
    ) -> ExprFact {
        match unwrap_expr(&comp.expression) {
            Expression::StringLiteral(lit) => {
                self.member_expr_fact(expr, &comp.object, &no_mistakes_core::ast::js_literal(lit))
            }
            Expression::NumericLiteral(num) => {
                self.member_expr_fact(expr, &comp.object, &num.value.to_string())
            }
            _ => ExprFact::Opaque(vec![self.expr_fact(fn_id, &comp.object)]),
        }
    }

    fn member_expr_fact(
        &mut self,
        expr: &Expression<'_>,
        object: &Expression<'_>,
        prop: &str,
    ) -> ExprFact {
        if let Some(target) = resolve_target(expr, self.facts, self.scoping, self.local_aliases) {
            return ExprFact::TargetRef(target);
        }
        let Expression::Identifier(obj) = unwrap_expr(object) else {
            return ExprFact::Opaque(vec![self.expr_fact(self.frame.id, object)]);
        };
        self.scoping
            .get_reference(obj.reference_id())
            .symbol_id()
            .map_or(ExprFact::Unknown, |sym| ExprFact::Binding {
                symbol: sym.index() as SymId,
                prop: Some(prop.to_owned()),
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
            offset: id.span.start,
        }
    }
}

fn literal_fact(expr: &Expression<'_>) -> ExprFact {
    let truthy = match expr {
        Expression::NullLiteral(_) => return ExprFact::Null,
        Expression::StringLiteral(lit) => !lit.value.is_empty(),
        Expression::NumericLiteral(lit) => lit.value != 0.0,
        Expression::BooleanLiteral(lit) => lit.value,
        _ => return ExprFact::Unknown,
    };
    if truthy {
        ExprFact::Defined
    } else {
        ExprFact::Falsy
    }
}
