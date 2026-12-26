use super::super::super::Collector;
use super::key::MAX_CONDITION_DEPTH;
use super::relation::LiteralKey;
use no_mistakes_ts_facts::ast::js_literal;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BinaryExpression, Expression, LogicalExpression};
use oxc_ast::AstKind;
use oxc_semantic::SymbolId;
use oxc_syntax::operator::{BinaryOperator, LogicalOperator, UnaryOperator};

impl<'ast> Collector<'_, 'ast> {
    pub(super) fn is_uninitialized_local_var(&self, symbol: SymbolId) -> bool {
        let nodes = self.bindings.semantic.nodes();
        let decl_id = self.bindings.semantic.scoping().symbol_declaration(symbol);
        let AstKind::VariableDeclarator(decl) = nodes.kind(decl_id) else {
            return false;
        };
        if decl.init.is_some() {
            return false;
        }
        let parent_id = nodes.parent_id(decl_id);
        let AstKind::VariableDeclaration(var_decl) = nodes.kind(parent_id) else {
            return false;
        };
        !var_decl.declare
            && !matches!(
                nodes.parent_kind(parent_id),
                AstKind::ForInStatement(_) | AstKind::ForOfStatement(_) | AstKind::TSModuleBlock(_)
            )
    }

    pub(in super::super) fn const_bool(
        &self,
        expression: &'ast Expression<'ast>,
        depth: usize,
    ) -> Option<bool> {
        if depth > MAX_CONDITION_DEPTH {
            return None;
        }
        let expr = unwrap_ts_wrappers(expression);
        if let Some(lit) = self.literal_key(expr) {
            return Some(lit.is_truthy());
        }
        match expr {
            Expression::UnaryExpression(unary) if unary.operator == UnaryOperator::LogicalNot => {
                self.const_bool(&unary.argument, depth + 1).map(|v| !v)
            }
            Expression::BinaryExpression(bin) => self.const_strict_eq(bin, depth + 1),
            Expression::LogicalExpression(logical) => self.const_logical(logical, depth + 1),
            Expression::CallExpression(call) => {
                self.const_bool(self.boolean_call_arg(call)?, depth + 1)
            }
            Expression::Identifier(ident) if self.bindings.symbol(ident).is_none() => {
                match ident.name.as_str() {
                    "NaN" => Some(false),
                    "Infinity" => Some(true),
                    _ => None,
                }
            }
            Expression::Identifier(ident) => {
                if self.bindings.symbol(ident).is_some_and(|s| {
                    self.is_immutable_symbol(s) && self.is_uninitialized_local_var(s)
                }) {
                    return Some(false);
                }
                self.const_bool(self.immutable_const_init(ident)?, depth + 1)
            }
            _ => None,
        }
    }

    fn const_logical(&self, logical: &'ast LogicalExpression<'ast>, depth: usize) -> Option<bool> {
        match logical.operator {
            LogicalOperator::And => match self.const_bool(&logical.left, depth)? {
                false => Some(false),
                true => self.const_bool(&logical.right, depth),
            },
            LogicalOperator::Or => match self.const_bool(&logical.left, depth)? {
                true => Some(true),
                false => self.const_bool(&logical.right, depth),
            },
            LogicalOperator::Coalesce => match self.const_literal(&logical.left, depth)? {
                LiteralKey::Null | LiteralKey::Undefined => self.const_bool(&logical.right, depth),
                lit => Some(lit.is_truthy()),
            },
        }
    }

    pub(super) fn is_known_boolean(
        &self,
        expression: &'ast Expression<'ast>,
        depth: usize,
    ) -> bool {
        if depth > MAX_CONDITION_DEPTH {
            return false;
        }
        match unwrap_ts_wrappers(expression) {
            Expression::BooleanLiteral(_) => true,
            Expression::UnaryExpression(unary) => unary.operator == UnaryOperator::LogicalNot,
            Expression::BinaryExpression(bin) => matches!(
                bin.operator,
                BinaryOperator::StrictEquality | BinaryOperator::StrictInequality
            ),
            Expression::CallExpression(call) => self.boolean_call_arg(call).is_some(),
            Expression::Identifier(ident) => self
                .immutable_const_init(ident)
                .is_some_and(|init| self.is_known_boolean(init, depth + 1)),
            _ => false,
        }
    }

    fn const_strict_eq(&self, bin: &'ast BinaryExpression<'ast>, depth: usize) -> Option<bool> {
        let equal = match bin.operator {
            BinaryOperator::StrictEquality => true,
            BinaryOperator::StrictInequality => false,
            _ => return None,
        };
        if let (Some(left), Some(right)) = (
            self.const_literal(&bin.left, depth),
            self.const_literal(&bin.right, depth),
        ) {
            return Some((left == right) == equal);
        }
        let non_bool_vs_bool = |a, b| {
            self.is_known_boolean(a, depth)
                && self
                    .const_literal(b, depth)
                    .is_some_and(|lit| !matches!(lit, LiteralKey::Bool(_)))
        };
        if non_bool_vs_bool(&bin.left, &bin.right) || non_bool_vs_bool(&bin.right, &bin.left) {
            return Some(!equal);
        }
        None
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
            Expression::UnaryExpression(_)
                | Expression::BinaryExpression(_)
                | Expression::CallExpression(_)
        ) {
            return self.const_bool(expr, depth).map(LiteralKey::Bool);
        }
        let Expression::Identifier(ident) = expr else {
            return None;
        };
        if self
            .bindings
            .symbol(ident)
            .is_some_and(|s| self.is_immutable_symbol(s) && self.is_uninitialized_local_var(s))
        {
            return Some(LiteralKey::Undefined);
        }
        self.const_literal(self.immutable_const_init(ident)?, depth + 1)
    }

    pub(super) fn literal_key(&self, expr: &'ast Expression<'ast>) -> Option<LiteralKey> {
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
