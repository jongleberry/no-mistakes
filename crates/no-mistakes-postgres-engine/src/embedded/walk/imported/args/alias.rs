//! One builder reachable through two arguments of an imported call.

use super::is_builder;
use crate::embedded::walk::ScopeVisitor;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, ObjectPropertyKind};

/// Whether an object or array argument holds the builder that the helper may
/// append to: the helper would see the appends in there too. Two names whose
/// builders cannot be told apart count as one.
pub(super) fn may_hold(
    visitor: &ScopeVisitor<'_>,
    value: &Expression<'_>,
    builder: &Expression<'_>,
) -> bool {
    match unwrap_ts_wrappers(value) {
        Expression::Identifier(ident) => {
            let same = match (
                visitor.builder_identity_for_init(value),
                visitor.builder_identity_for_init(builder),
            ) {
                (Some(value), Some(builder)) => value == builder,
                _ => true,
            };
            same && is_builder(visitor, ident.name.as_str())
        }
        Expression::ObjectExpression(object) => object.properties.iter().any(|property| {
            matches!(property, ObjectPropertyKind::ObjectProperty(property)
                if may_hold(visitor, &property.value, builder))
        }),
        Expression::ArrayExpression(array) => array.elements.iter().any(|element| {
            element
                .as_expression()
                .is_some_and(|item| may_hold(visitor, item, builder))
        }),
        _ => false,
    }
}
