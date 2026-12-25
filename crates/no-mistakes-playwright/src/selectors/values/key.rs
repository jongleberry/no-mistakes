//! Which member the brackets of `MAP[key]` name.

use super::expression::unwrap;
use super::leaves::string_of;
use super::Resolver;
use oxc_ast::ast::Expression;
use oxc_ast::AstKind;

pub(super) enum Key {
    /// Always this member.
    One(String),
    /// Always the same member, but this file does not say which.
    Elsewhere,
    /// Another member for another value of a variable.
    Any,
}

/// The key a literal names. A number is the same key as its text.
pub(super) fn literal_key(expression: &Expression<'_>) -> Option<String> {
    match unwrap(expression) {
        Expression::NumericLiteral(number) => Some(number.value.to_string()),
        other => string_of(other),
    }
}

impl<'a> Resolver<'_, 'a> {
    /// Follows names that are never written to the literal they stand for.
    pub(super) fn key(&self, expression: &Expression<'a>) -> Key {
        let semantic = self.file.semantic();
        let mut key = unwrap(expression);
        let mut seen = Vec::new();
        loop {
            if let Some(text) = literal_key(key) {
                return Key::One(text);
            }
            let (name, member) = match key {
                Expression::Identifier(name) => (name, false),
                Expression::StaticMemberExpression(read) => match unwrap(&read.object) {
                    Expression::Identifier(object) => (object, true),
                    _ => return Key::Any,
                },
                _ => return Key::Any,
            };
            let Some(symbol) = self.symbol_of(name) else {
                return Key::Any;
            };
            let declaration = semantic.scoping().symbol_declaration(symbol);
            if matches!(
                semantic.nodes().kind(declaration),
                AstKind::ImportSpecifier(_)
                    | AstKind::ImportDefaultSpecifier(_)
                    | AstKind::ImportNamespaceSpecifier(_)
                    | AstKind::TSEnumDeclaration(_)
            ) {
                return Key::Elsewhere;
            }
            if seen.contains(&symbol) || !self.file.writes(symbol).assigned.is_empty() {
                return Key::Any;
            }
            seen.push(symbol);
            match self.initializer(declaration, symbol).map(unwrap) {
                Some(Expression::ObjectExpression(_)) if member => return Key::Elsewhere,
                Some(next) if !member => key = next,
                _ => return Key::Any,
            }
        }
    }
}
