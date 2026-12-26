use super::super::super::Collector;
use super::super::choices::Choice;
use super::relation::{ConditionKey, LiteralKey, MemberRoot};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, IdentifierReference};
use oxc_syntax::operator::{BinaryOperator, UnaryOperator};

pub(super) const MAX_CONDITION_DEPTH: usize = 16;

impl<'ast> Collector<'_, 'ast> {
    pub(super) fn comparable_choice(&self, choice: Choice<'ast>) -> Option<(ConditionKey, bool)> {
        self.comparable_expr(choice.test, choice.taken, 0)
    }

    fn comparable_expr(
        &self,
        expression: &'ast Expression<'ast>,
        mut taken: bool,
        depth: usize,
    ) -> Option<(ConditionKey, bool)> {
        if depth > MAX_CONDITION_DEPTH {
            return None;
        }
        let mut expr = unwrap_ts_wrappers(expression);
        loop {
            match expr {
                Expression::UnaryExpression(unary) => {
                    if unary.operator != UnaryOperator::LogicalNot {
                        return None;
                    }
                    taken = !taken;
                    expr = unwrap_ts_wrappers(&unary.argument);
                }
                Expression::CallExpression(call) => {
                    let Some(arg) = self.boolean_call_arg(call) else {
                        return None;
                    };
                    expr = unwrap_ts_wrappers(arg);
                }
                _ => break,
            }
        }
        if let Expression::BinaryExpression(bin) = expr {
            let equal = match bin.operator {
                BinaryOperator::StrictEquality => true,
                BinaryOperator::StrictInequality => false,
                _ => return None,
            };
            return self.strict_eq_expr(&bin.left, &bin.right, equal, taken, depth + 1);
        }
        if let Expression::Identifier(ident) = expr {
            return self.resolve_ident(ident, taken, depth);
        }
        Some((self.comparable_member(expr)?, taken))
    }

    fn strict_eq_expr(
        &self,
        left: &'ast Expression<'ast>,
        right: &'ast Expression<'ast>,
        equal: bool,
        taken: bool,
        depth: usize,
    ) -> Option<(ConditionKey, bool)> {
        let (other, lit) = if let Some(lit) = self.literal_key(right) {
            (left, lit)
        } else {
            (right, self.literal_key(left)?)
        };
        if let Some((key, polarity)) = self.resolve_boolean(other, depth) {
            let LiteralKey::Bool(b) = lit else {
                return None;
            };
            return Some((key, (polarity == b) == (equal == taken)));
        }
        let subject = self.resolve_value(other, depth)?;
        let expected = if equal { taken } else { !taken };
        Some((ConditionKey::StrictEq(Box::new(subject), lit), expected))
    }

    fn resolve_boolean(
        &self,
        expression: &'ast Expression<'ast>,
        depth: usize,
    ) -> Option<(ConditionKey, bool)> {
        if depth > MAX_CONDITION_DEPTH {
            return None;
        }
        let expr = unwrap_ts_wrappers(expression);
        match expr {
            Expression::UnaryExpression(unary) if unary.operator == UnaryOperator::LogicalNot => {
                self.comparable_expr(&unary.argument, false, depth + 1)
            }
            Expression::CallExpression(call) => {
                let arg = self.boolean_call_arg(call)?;
                self.comparable_expr(arg, true, depth + 1)
            }
            Expression::BinaryExpression(bin)
                if matches!(
                    bin.operator,
                    BinaryOperator::StrictEquality | BinaryOperator::StrictInequality
                ) =>
            {
                self.comparable_expr(expr, true, depth + 1)
            }
            Expression::Identifier(ident) => {
                self.resolve_boolean(self.immutable_const_init(ident)?, depth + 1)
            }
            _ => None,
        }
    }

    fn resolve_value(
        &self,
        expression: &'ast Expression<'ast>,
        depth: usize,
    ) -> Option<ConditionKey> {
        if depth > MAX_CONDITION_DEPTH {
            return None;
        }
        let expr = unwrap_ts_wrappers(expression);
        if let Expression::Identifier(ident) = expr {
            let symbol = self.bindings.symbol(ident)?;
            if !self.is_immutable_symbol(symbol) {
                return None;
            }
            if let Some(init) = self.bindings.constant_initializer(ident) {
                if self.is_known_boolean(init, depth + 1) {
                    return None;
                }
                return Some(
                    self.resolve_value(init, depth + 1)
                        .unwrap_or(ConditionKey::OpaqueSymbol(symbol)),
                );
            }
            return Some(ConditionKey::Symbol(symbol));
        }
        self.comparable_member(expr)
    }

    fn resolve_ident(
        &self,
        ident: &'ast IdentifierReference<'ast>,
        taken: bool,
        depth: usize,
    ) -> Option<(ConditionKey, bool)> {
        if depth > MAX_CONDITION_DEPTH {
            return None;
        }
        let symbol = self.bindings.symbol(ident)?;
        if !self.is_immutable_symbol(symbol) {
            return None;
        }
        if let Some(init) = self.bindings.constant_initializer(ident) {
            return Some(
                self.comparable_expr(init, taken, depth + 1)
                    .unwrap_or((ConditionKey::OpaqueSymbol(symbol), taken)),
            );
        }
        Some((ConditionKey::Symbol(symbol), taken))
    }

    fn comparable_member(&self, expr: &'ast Expression<'ast>) -> Option<ConditionKey> {
        let mut props = Vec::new();
        let mut current = expr;
        while let Some(member) = current.as_member_expression() {
            let prop = member.static_property_name()?.as_str()?;
            props.push(prop.to_owned());
            current = unwrap_ts_wrappers(member.object());
        }
        if props.is_empty() {
            return None;
        }
        let root = match current {
            Expression::Identifier(ident) => match self.bindings.symbol(ident) {
                None if ident.name == "process" => MemberRoot::Process,
                Some(sym) if self.is_immutable_symbol(sym) && !self.is_symbol_changed(sym) => {
                    MemberRoot::Symbol(sym)
                }
                _ => return None,
            },
            Expression::ImportMeta(_) => MemberRoot::ImportMeta,
            _ => return None,
        };
        props.reverse();
        Some(ConditionKey::Member(root, props))
    }
}
