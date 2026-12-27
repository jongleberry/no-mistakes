//! The syntactic shape test for values that may be SQL fragments.

use crate::embedded::tags::fragments::holds_fragment;
use crate::embedded::walk::resolve::compose::tag_shadowed;
use crate::embedded::walk::ScopeVisitor;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{ArrayExpressionElement, Expression, ObjectPropertyKind};

/// Whether the expression is, holds or may be a fragment. Besides the shapes
/// [`holds_fragment`] knows, an object property, array element or conditional
/// arm may be an alias or call of an imported name, which the per-file scan
/// cannot follow and therefore must not bind either.
pub(in crate::embedded::walk) fn may_be_fragment(
    visitor: &ScopeVisitor<'_>,
    init: &Expression<'_>,
) -> bool {
    fragment_shape(visitor, init, true)
}

/// The same shape test with imported calls left to the call-result classifier.
/// Aliases and member reads still count: only the call result is narrowed.
pub(in crate::embedded::walk) fn may_be_non_call_fragment(
    visitor: &ScopeVisitor<'_>,
    init: &Expression<'_>,
) -> bool {
    fragment_shape(visitor, init, false)
}

fn fragment_shape(visitor: &ScopeVisitor<'_>, init: &Expression<'_>, calls: bool) -> bool {
    if holds_fragment(
        init,
        false,
        &mut |shadowed| tag_shadowed(shadowed, visitor),
        visitor.functions.imported_sql_tags(),
    ) || imported_shape(visitor, init, calls)
    {
        return true;
    }
    match unwrap_ts_wrappers(init) {
        Expression::ObjectExpression(object) => object.properties.iter().any(|property| {
            let value = match property {
                ObjectPropertyKind::ObjectProperty(property) => Some(&property.value),
                ObjectPropertyKind::SpreadProperty(spread) => Some(&spread.argument),
                ObjectPropertyKind::MethodProperty(_) => None,
            };
            value.is_some_and(|value| fragment_shape(visitor, value, calls))
        }),
        Expression::ArrayExpression(array) => array.elements.iter().any(|element| {
            let value = match element {
                ArrayExpressionElement::SpreadElement(spread) => Some(&spread.argument),
                element => element.as_expression(),
            };
            value.is_some_and(|value| fragment_shape(visitor, value, calls))
        }),
        Expression::ConditionalExpression(conditional) => {
            fragment_shape(visitor, &conditional.consequent, calls)
                || fragment_shape(visitor, &conditional.alternate, calls)
        }
        Expression::LogicalExpression(logical) => {
            fragment_shape(visitor, &logical.left, calls)
                || fragment_shape(visitor, &logical.right, calls)
        }
        _ => false,
    }
}

/// An alias or a call of an imported name may stand for a fragment another
/// module wrote; the per-file scan cannot follow it, so the importer must not
/// bind the export either.
fn imported_shape(visitor: &ScopeVisitor<'_>, init: &Expression<'_>, calls: bool) -> bool {
    let root = match unwrap_ts_wrappers(init) {
        Expression::Identifier(ident) => Some(ident.name.as_str()),
        Expression::CallExpression(call) if calls => match unwrap_ts_wrappers(&call.callee) {
            Expression::Identifier(ident) => Some(ident.name.as_str()),
            Expression::StaticMemberExpression(member) => member_root(member),
            _ => None,
        },
        Expression::StaticMemberExpression(member) => member_root(member),
        _ => None,
    };
    root.is_some_and(|name| {
        !visitor.shadowed_locally(name)
            && (visitor.imported_names.contains(name) || visitor.constant_namespaces.contains(name))
    })
}

fn member_root<'a>(member: &'a oxc_ast::ast::StaticMemberExpression<'a>) -> Option<&'a str> {
    match unwrap_ts_wrappers(&member.object) {
        Expression::Identifier(ident) => Some(ident.name.as_str()),
        _ => None,
    }
}
