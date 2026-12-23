//! Strings that one file proves: literals, templates without substitutions and
//! `const` bindings of either.

use super::bindings::Bindings;
use super::PropertyValue;
use oxc_ast::ast::{BindingPattern, Expression, VariableDeclarationKind};
use oxc_ast::AstKind;

/// The value of a string literal, or of a template without substitutions.
pub(super) fn literal(expression: &Expression<'_>) -> Option<String> {
    match expression.get_inner_expression() {
        Expression::StringLiteral(literal) => Some(literal.value.display().to_string()),
        Expression::TemplateLiteral(template) if template.expressions.is_empty() => template
            .quasis
            .first()
            .and_then(|quasi| quasi.value.cooked)
            .map(|cooked| cooked.display().to_string()),
        _ => None,
    }
}

impl<'a> Bindings<'_, 'a> {
    pub(super) fn string(&mut self, expression: &'a Expression<'a>) -> Option<String> {
        match self.value(expression) {
            PropertyValue::Static(value) => Some(value),
            _ => None,
        }
    }

    pub(super) fn value(&mut self, expression: &'a Expression<'a>) -> PropertyValue {
        if let Some(value) = literal(expression) {
            return PropertyValue::Static(value);
        }
        if let Expression::Identifier(identifier) = expression.get_inner_expression() {
            if let Some(value) = self
                .symbol(identifier)
                .and_then(|symbol| self.constant(symbol))
            {
                return value;
            }
        }
        if self.expression(expression).is_imported() {
            PropertyValue::Imported
        } else {
            PropertyValue::NotStatic
        }
    }

    /// The value of a plain `const name = ...` binding.
    fn constant(&mut self, symbol: oxc_semantic::SymbolId) -> Option<PropertyValue> {
        let (node, AstKind::VariableDeclarator(declarator)) = self.declaration(symbol) else {
            return None;
        };
        let constant = matches!(
            self.semantic.nodes().parent_kind(node),
            AstKind::VariableDeclaration(declaration)
                if declaration.kind == VariableDeclarationKind::Const
        );
        if !constant || !matches!(declarator.id, BindingPattern::BindingIdentifier(_)) {
            return None;
        }
        let init = declarator.init.as_ref()?;
        self.follow(symbol, |bindings| bindings.value(init))
    }
}
