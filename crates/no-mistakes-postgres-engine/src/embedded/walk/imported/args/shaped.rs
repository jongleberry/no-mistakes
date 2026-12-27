//! The shape test for fragment-like values in holder initializers.

use crate::embedded::tags::fragments::holds_fragment;
use crate::embedded::walk::resolve::compose::tag_shadowed;
use crate::embedded::walk::ScopeVisitor;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{ArrayExpressionElement, Expression, ObjectPropertyKind};

pub(super) fn shaped_value(visitor: &ScopeVisitor<'_>, expr: &Expression<'_>) -> bool {
    if holds_fragment(
        expr,
        false,
        &mut |name| tag_shadowed(name, visitor),
        visitor.functions.imported_sql_tags(),
    ) {
        return true;
    }
    match unwrap_ts_wrappers(expr) {
        Expression::Identifier(ident) => {
            // A recorded holder only exists for fragment-shaped content, and
            // it covers a local copy of an import the name check cannot see.
            (visitor.imported_names.contains(ident.name.as_str())
                && !visitor.shadowed_locally(ident.name.as_str()))
                || visitor
                    .literal_objects
                    .holder(&visitor.scopes, ident.name.as_str())
                    .is_some()
        }
        Expression::ConditionalExpression(conditional) => {
            shaped_value(visitor, &conditional.consequent)
                || shaped_value(visitor, &conditional.alternate)
        }
        Expression::ObjectExpression(object) => {
            object.properties.iter().any(|property| match property {
                ObjectPropertyKind::ObjectProperty(property) => {
                    shaped_value(visitor, &property.value)
                }
                ObjectPropertyKind::SpreadProperty(spread) => {
                    shaped_value(visitor, &spread.argument)
                }
                ObjectPropertyKind::MethodProperty(_) => false,
            })
        }
        Expression::ArrayExpression(array) => array.elements.iter().any(|element| {
            let value = match element {
                ArrayExpressionElement::SpreadElement(spread) => Some(&spread.argument),
                element => element.as_expression(),
            };
            value.is_some_and(|value| shaped_value(visitor, value))
        }),
        _ => false,
    }
}
