use super::super::super::Collector;
use super::super::choices::Choice;
use no_mistakes_ts_facts::ast::js_literal;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;
use oxc_semantic::SymbolId;
use oxc_syntax::operator::{BinaryOperator, UnaryOperator};

const MAX_CONDITION_DEPTH: usize = 16;

#[derive(PartialEq, Eq)]
pub(super) enum MemberRoot {
    Symbol(SymbolId),
    Process,
    ImportMeta,
}

#[derive(PartialEq, Eq)]
pub(super) enum LiteralKey {
    Bool(bool),
    Null,
    Undefined,
    String(String),
    Number(u64),
}

#[derive(PartialEq, Eq)]
pub(super) enum ConditionKey {
    Symbol(SymbolId),
    Member(MemberRoot, Vec<String>),
    StrictEq(Box<ConditionKey>, LiteralKey),
}

pub(super) enum KeyRelation {
    Forced(bool),
    Independent,
    Uncomparable,
}

fn base_subject(key: &ConditionKey) -> &ConditionKey {
    match key {
        ConditionKey::StrictEq(subject, _) => subject,
        subject => subject,
    }
}

pub(super) fn compare_keys(
    known: &ConditionKey,
    known_taken: bool,
    inner: &ConditionKey,
    inner_taken: bool,
) -> KeyRelation {
    if known == inner {
        return KeyRelation::Forced(known_taken == inner_taken);
    }
    if let (ConditionKey::StrictEq(s1, l1), ConditionKey::StrictEq(s2, l2)) = (known, inner) {
        if s1 == s2 && l1 != l2 {
            return if known_taken {
                KeyRelation::Forced(!inner_taken)
            } else {
                KeyRelation::Independent
            };
        }
    }
    if base_subject(known) == base_subject(inner) {
        return KeyRelation::Uncomparable;
    }
    KeyRelation::Independent
}

impl<'ast> Collector<'_, 'ast> {
    fn is_immutable_symbol(&self, symbol: SymbolId) -> bool {
        let scope = self.bindings.semantic.scoping();
        !scope.get_resolved_references(symbol).any(|r| r.is_write())
    }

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
        while let Expression::UnaryExpression(unary) = expr {
            if unary.operator != UnaryOperator::LogicalNot {
                return None;
            }
            taken = !taken;
            expr = unwrap_ts_wrappers(&unary.argument);
        }
        if let Expression::BinaryExpression(bin) = expr {
            let equal = match bin.operator {
                BinaryOperator::StrictEquality => true,
                BinaryOperator::StrictInequality => false,
                _ => return None,
            };
            let (subject, lit) = self.strict_eq_pair(&bin.left, &bin.right, depth + 1)?;
            let expected = if equal { taken } else { !taken };
            return Some((ConditionKey::StrictEq(Box::new(subject), lit), expected));
        }
        let key = self.comparable_subject(expr, depth)?;
        Some((key, taken))
    }

    fn comparable_subject(
        &self,
        expression: &'ast Expression<'ast>,
        depth: usize,
    ) -> Option<ConditionKey> {
        if depth > MAX_CONDITION_DEPTH {
            return None;
        }
        let expr = unwrap_ts_wrappers(expression);
        match expr {
            Expression::Identifier(ident) => {
                let symbol = self.bindings.symbol(ident)?;
                if !self.is_immutable_symbol(symbol) {
                    return None;
                }
                if let Some(init) = self.bindings.constant_initializer(ident) {
                    if let Some((key, true)) = self.comparable_expr(init, true, depth + 1) {
                        return Some(key);
                    }
                }
                Some(ConditionKey::Symbol(symbol))
            }
            _ => self.comparable_member(expr),
        }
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

    fn strict_eq_pair(
        &self,
        left: &'ast Expression<'ast>,
        right: &'ast Expression<'ast>,
        depth: usize,
    ) -> Option<(ConditionKey, LiteralKey)> {
        if let Some(lit) = self.literal_key(right) {
            return Some((self.comparable_subject(left, depth)?, lit));
        }
        let lit = self.literal_key(left)?;
        Some((self.comparable_subject(right, depth)?, lit))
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
