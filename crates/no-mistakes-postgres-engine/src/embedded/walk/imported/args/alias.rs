//! Builders reachable from outside the argument that names them.

use super::is_builder;
use crate::embedded::walk::ScopeVisitor;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression, ObjectPropertyKind};

/// Whether an object or array argument holds the builder that the helper may
/// append to: the helper would see the appends in there too. Two names whose
/// builders cannot be told apart count as one.
pub(super) fn may_hold(
    visitor: &ScopeVisitor<'_>,
    value: &Expression<'_>,
    builder: &Expression<'_>,
) -> bool {
    let builder = visitor.builder_identity_for_init(builder);
    any_builder(visitor, value, &|name| {
        let held = visitor.lookup(name).and_then(|it| it.builder_identity);
        held.is_none() || builder.is_none() || held == builder
    })
}

/// Whether an argument names a builder that a nested function also mentions.
/// That function may be written further down and still run before this call, so
/// the text known here may not be all of it.
pub(super) fn any_captured(visitor: &ScopeVisitor<'_>, call: &CallExpression<'_>) -> bool {
    let captured = |name: &str| visitor.is_captured(name, call.span.start);
    let mut arguments = call.arguments.iter().filter_map(|arg| arg.as_expression());
    arguments.any(|argument| {
        any_builder(visitor, argument, &|name| {
            let held = visitor.lookup(name).and_then(|it| it.builder_identity);
            captured(name)
                || held.is_some()
                    && visitor
                        .scopes
                        .iter()
                        .flatten()
                        .any(|(other, binding)| binding.builder_identity == held && captured(other))
        })
    })
}

/// Whether `test` holds for a builder named by `value`, or inside it.
fn any_builder(
    visitor: &ScopeVisitor<'_>,
    value: &Expression<'_>,
    test: &dyn Fn(&str) -> bool,
) -> bool {
    match unwrap_ts_wrappers(value) {
        Expression::Identifier(ident) => {
            is_builder(visitor, ident.name.as_str()) && test(ident.name.as_str())
        }
        Expression::ObjectExpression(object) => object.properties.iter().any(|property| {
            matches!(property, ObjectPropertyKind::ObjectProperty(property)
                if any_builder(visitor, &property.value, test))
        }),
        Expression::ArrayExpression(array) => array.elements.iter().any(|element| {
            element
                .as_expression()
                .is_some_and(|item| any_builder(visitor, item, test))
        }),
        _ => false,
    }
}
