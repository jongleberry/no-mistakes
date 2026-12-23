//! What a variable is bound to, through its pattern and later assignments.

use super::bindings::Bindings;
use super::origin::Origin;
use oxc_ast::ast::{BindingPattern, Expression, VariableDeclarator};
use oxc_ast::AstKind;
use oxc_semantic::SymbolId;
use oxc_syntax::operator::AssignmentOperator;

impl<'a> Bindings<'_, 'a> {
    /// A variable holds its initializer and everything assigned to it later.
    pub(super) fn variable(
        &mut self,
        symbol: SymbolId,
        declarator: &'a VariableDeclarator<'a>,
    ) -> Origin {
        let initial = declarator
            .init
            .as_ref()
            .map(|init| self.pattern(&declarator.id, symbol, init));
        let assigned: Vec<&'a Expression<'a>> = self
            .semantic
            .symbol_references(symbol)
            .filter(|reference| reference.is_write())
            .filter_map(
                |reference| match self.semantic.nodes().parent_kind(reference.node_id()) {
                    AstKind::AssignmentExpression(assignment)
                        if assignment.operator != AssignmentOperator::Addition =>
                    {
                        Some(&assignment.right)
                    }
                    _ => None,
                },
            )
            .collect();
        if assigned.is_empty() {
            return initial.unwrap_or(Origin::Other);
        }
        let mut origins: Vec<_> = initial.into_iter().collect();
        for expression in assigned {
            origins.push(self.expression(expression));
        }
        Origin::Either(origins)
    }

    /// What `symbol` takes from `init` through the declarator's pattern.
    fn pattern(
        &mut self,
        pattern: &BindingPattern<'a>,
        symbol: SymbolId,
        init: &'a Expression<'a>,
    ) -> Origin {
        match pattern {
            BindingPattern::BindingIdentifier(_) => self.expression(init),
            BindingPattern::ObjectPattern(object) => {
                let property = object
                    .properties
                    .iter()
                    .find(|property| binds(&property.value, symbol));
                match property {
                    Some(property) => {
                        let name = property
                            .key
                            .static_name()
                            .map(|name| name.as_js_str().display().to_string());
                        self.expression(init).member(name.as_deref())
                    }
                    None => Origin::Other,
                }
            }
            _ => Origin::Other,
        }
    }
}

/// Whether `pattern` is the plain binding of `symbol`, with or without a default.
fn binds(pattern: &BindingPattern<'_>, symbol: SymbolId) -> bool {
    match pattern {
        BindingPattern::BindingIdentifier(id) => id.symbol_id.get() == Some(symbol),
        BindingPattern::AssignmentPattern(assignment) => binds(&assignment.left, symbol),
        _ => false,
    }
}
