use super::super::Collector;
use super::choices::{Choice, Choices};
use no_mistakes_ts_facts::ast::js_literal;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BinaryExpression, Expression};
use oxc_syntax::operator::{BinaryOperator, UnaryOperator};

mod key;
use key::{compare_keys, KeyRelation, LiteralKey, MAX_CONDITION_DEPTH};

pub(super) enum BranchOutcome {
    Forced(bool),
    Both,
    Uncomparable,
}

impl<'ast> Collector<'_, 'ast> {
    pub(super) fn compare_condition(
        &self,
        test: &'ast Expression<'ast>,
        choices: &Choices<'ast>,
    ) -> BranchOutcome {
        if let Some(val) = self.const_bool(test, 0) {
            return BranchOutcome::Forced(val);
        }
        if choices.is_empty() {
            return BranchOutcome::Both;
        }
        let inner = self.comparable_choice(Choice::new(test, true));
        let mut saw_uncomparable = inner.is_none();
        for known in choices.iter() {
            let Some((known_key, known_taken)) = self.comparable_choice(*known) else {
                saw_uncomparable = true;
                continue;
            };
            let Some((inner_key, inner_taken)) = &inner else {
                continue;
            };
            match compare_keys(&known_key, known_taken, inner_key, *inner_taken) {
                KeyRelation::Forced(val) => return BranchOutcome::Forced(val),
                KeyRelation::Uncomparable => saw_uncomparable = true,
                KeyRelation::Independent => {}
            }
        }
        if saw_uncomparable {
            BranchOutcome::Uncomparable
        } else {
            BranchOutcome::Both
        }
    }

    fn const_bool(&self, expression: &'ast Expression<'ast>, depth: usize) -> Option<bool> {
        if depth > MAX_CONDITION_DEPTH {
            return None;
        }
        let expr = unwrap_ts_wrappers(expression);
        if let Some(lit) = self.literal_key(expr) {
            return Some(match lit {
                LiteralKey::Bool(val) => val,
                LiteralKey::Null | LiteralKey::Undefined => false,
                LiteralKey::String(s) => !s.is_empty(),
                LiteralKey::Number(bits) => f64::from_bits(bits) != 0.0,
            });
        }
        match expr {
            Expression::UnaryExpression(unary) if unary.operator == UnaryOperator::LogicalNot => {
                self.const_bool(&unary.argument, depth + 1).map(|v| !v)
            }
            Expression::BinaryExpression(bin) => self.const_strict_eq(bin, depth + 1),
            Expression::Identifier(ident) => {
                let symbol = self.bindings.symbol(ident)?;
                if !self.is_immutable_symbol(symbol) {
                    return None;
                }
                self.const_bool(self.bindings.constant_initializer(ident)?, depth + 1)
            }
            _ => None,
        }
    }

    fn const_strict_eq(&self, bin: &'ast BinaryExpression<'ast>, depth: usize) -> Option<bool> {
        let equal = match bin.operator {
            BinaryOperator::StrictEquality => true,
            BinaryOperator::StrictInequality => false,
            _ => return None,
        };
        let left = self.const_literal(&bin.left, depth)?;
        let right = self.const_literal(&bin.right, depth)?;
        Some((left == right) == equal)
    }

    fn const_literal(
        &self,
        expression: &'ast Expression<'ast>,
        depth: usize,
    ) -> Option<LiteralKey> {
        if depth > MAX_CONDITION_DEPTH {
            return None;
        }
        let expr = unwrap_ts_wrappers(expression);
        if let Some(lit) = self.literal_key(expr) {
            return Some(lit);
        }
        if matches!(
            expr,
            Expression::UnaryExpression(_) | Expression::BinaryExpression(_)
        ) {
            return self.const_bool(expr, depth).map(LiteralKey::Bool);
        }
        let Expression::Identifier(ident) = expr else {
            return None;
        };
        let symbol = self.bindings.symbol(ident)?;
        if !self.is_immutable_symbol(symbol) {
            return None;
        }
        self.const_literal(self.bindings.constant_initializer(ident)?, depth + 1)
    }

    fn literal_key(&self, expr: &'ast Expression<'ast>) -> Option<LiteralKey> {
        match unwrap_ts_wrappers(expr) {
            Expression::BooleanLiteral(lit) => Some(LiteralKey::Bool(lit.value)),
            Expression::NullLiteral(_) => Some(LiteralKey::Null),
            Expression::Identifier(ident)
                if ident.name == "undefined" && self.bindings.symbol(ident).is_none() =>
            {
                Some(LiteralKey::Undefined)
            }
            Expression::StringLiteral(lit) => {
                Some(LiteralKey::String(js_literal(lit).into_owned()))
            }
            Expression::NumericLiteral(lit) if lit.value.is_finite() => {
                let normalized = if lit.value == 0.0 { 0.0 } else { lit.value };
                Some(LiteralKey::Number(normalized.to_bits()))
            }
            _ => None,
        }
    }
}
