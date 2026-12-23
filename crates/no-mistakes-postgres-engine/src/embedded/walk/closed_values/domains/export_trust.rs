//! Exported literal `as const` arrays. An importer could write to one, so it
//! stays refused inside functions until the request-wide pass has read every
//! importer. This pass only names the arrays that pass could admit.
use super::super::super::const_literals::LiteralObjects;
use super::super::relation::unwrap_const_preserving;
use super::unwrap_ts_wrappers;
use crate::embedded::SqlProjectionDemand;
use oxc_ast::ast::{
    ArrayExpressionElement, BindingPattern, Declaration, Expression, ObjectPropertyKind, Program,
    Statement, VariableDeclarator,
};

/// No annotation to widen it, no spread to share rows with a mutable source,
/// and only primitive literal values, so every field read hands out a primitive.
pub(super) fn literal_as_const(item: &VariableDeclarator<'_>) -> bool {
    let Some(init) = item.init.as_ref() else {
        return false;
    };
    let (Expression::ArrayExpression(array), true) = unwrap_const_preserving(init) else {
        return false;
    };
    item.type_annotation.is_none() && array.elements.iter().all(literal_element)
}

/// `{ .. } as const`, unannotated.
pub(super) fn object_as_const(item: &VariableDeclarator<'_>) -> bool {
    item.type_annotation.is_none()
        && item.init.as_ref().is_some_and(|init| {
            matches!(
                unwrap_const_preserving(init),
                (Expression::ObjectExpression(_), true)
            )
        })
}

/// A tuple whose declared element type is exactly its strings: an element cast
/// such as `'a' as string` widens the type though the value stays.
pub(super) fn declared_literal_tuple(item: &VariableDeclarator<'_>) -> bool {
    let Some(Expression::ArrayExpression(array)) = item.init.as_ref().map(unwrap_ts_wrappers)
    else {
        return false;
    };
    literal_as_const(item)
        && array.elements.iter().all(|element| {
            element.as_expression().is_some_and(|value| {
                matches!(
                    unwrap_const_preserving(value).0,
                    Expression::StringLiteral(_)
                )
            })
        })
}

fn literal_element(element: &ArrayExpressionElement<'_>) -> bool {
    match element.as_expression().map(unwrap_ts_wrappers) {
        Some(Expression::StringLiteral(_)) => true,
        Some(Expression::ObjectExpression(object)) => object.properties.iter().all(|property| {
            matches!(property, ObjectPropertyKind::ObjectProperty(p) if !p.key.is_computed()
                && (matches!(unwrap_ts_wrappers(&p.value), Expression::StringLiteral(_))
                    || super::row::is_primitive_metadata(&p.value)))
        }),
        _ => false,
    }
}

pub(in crate::embedded) fn eligible_exports(program: &Program<'_>) -> Vec<String> {
    program
        .body
        .iter()
        .filter_map(|statement| match statement {
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::VariableDeclaration(v) if v.kind.is_const() => Some(v),
                _ => None,
            },
            _ => None,
        })
        .flat_map(|declaration| &declaration.declarations)
        .filter(|item| literal_as_const(item))
        .filter_map(|item| match &item.id {
            BindingPattern::BindingIdentifier(name) => Some(name.name.to_string()),
            _ => None,
        })
        .collect()
}

impl LiteralObjects {
    pub(in crate::embedded::walk) fn for_demand(demand: &SqlProjectionDemand) -> Self {
        let mut literal_objects = Self::default();
        let domains = &mut literal_objects.closed.domains;
        domains.trust_exports = demand.trust_exported_literals;

        literal_objects
    }
}
