use super::{FiniteEval, LexicalScopes};
use crate::csp_allowed_origins::finite::{FiniteExpr, MAX_EVAL_DEPTH};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BinaryOperator, Expression, TemplateLiteral};

impl LexicalScopes {
    pub(in super::super) fn eval_finite(&self, expr: &Expression<'_>) -> Option<FiniteExpr> {
        match self.eval_finite_status(expr) {
            FiniteEval::Finite(value) => Some(value),
            FiniteEval::Overflow | FiniteEval::Unknown => None,
        }
    }

    pub(in super::super) fn eval_finite_status(&self, expr: &Expression<'_>) -> FiniteEval {
        self.eval_finite_inner(expr, 0)
    }

    fn eval_finite_inner(&self, expr: &Expression<'_>, depth: usize) -> FiniteEval {
        if depth >= MAX_EVAL_DEPTH {
            return FiniteEval::Overflow;
        }
        match unwrap_ts_wrappers(expr) {
            Expression::StringLiteral(lit) => FiniteEval::Finite(FiniteExpr::literal(
                no_mistakes_ts_facts::ast::js_literal(lit).into_owned(),
            )),
            Expression::TemplateLiteral(tpl) => self.eval_template(tpl, depth),
            Expression::BinaryExpression(bin) if bin.operator == BinaryOperator::Addition => {
                let left = match self.eval_finite_inner(&bin.left, depth + 1) {
                    FiniteEval::Finite(v) => v,
                    other => return other,
                };
                let right = match self.eval_finite_inner(&bin.right, depth + 1) {
                    FiniteEval::Finite(v) => v,
                    other => return other,
                };
                FiniteExpr::concat(left, right).map_or(FiniteEval::Overflow, FiniteEval::Finite)
            }
            Expression::ConditionalExpression(cond) => {
                let consequent = match self.eval_finite_inner(&cond.consequent, depth + 1) {
                    FiniteEval::Finite(v) => v,
                    other => return other,
                };
                let alternate = match self.eval_finite_inner(&cond.alternate, depth + 1) {
                    FiniteEval::Finite(v) => v,
                    other => return other,
                };
                FiniteExpr::choice(consequent, alternate)
                    .map_or(FiniteEval::Overflow, FiniteEval::Finite)
            }
            Expression::Identifier(id) => self
                .lookup(id.name.as_str())
                .cloned()
                .map_or(FiniteEval::Unknown, FiniteEval::Finite),
            _ => FiniteEval::Unknown,
        }
    }

    fn eval_template(&self, tpl: &TemplateLiteral<'_>, depth: usize) -> FiniteEval {
        let mut acc = FiniteExpr::literal(String::new());
        for (idx, quasi) in tpl.quasis.iter().enumerate() {
            if quasi.value.cooked.is_none() {
                return FiniteEval::Unknown;
            }
            let text = no_mistakes_ts_facts::ast::template_quasi_text(quasi).into_owned();
            if !text.is_empty() {
                let Some(next) = FiniteExpr::concat(acc, FiniteExpr::literal(text)) else {
                    return FiniteEval::Overflow;
                };
                acc = next;
            }
            if let Some(inner) = tpl.expressions.get(idx) {
                let part = match self.eval_finite_inner(inner, depth + 1) {
                    FiniteEval::Finite(v) => v,
                    other => return other,
                };
                let Some(next) = FiniteExpr::concat(acc, part) else {
                    return FiniteEval::Overflow;
                };
                acc = next;
            }
        }
        FiniteEval::Finite(acc)
    }
}
