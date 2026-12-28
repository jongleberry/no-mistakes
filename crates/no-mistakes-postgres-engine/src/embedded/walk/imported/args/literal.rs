//! Object literals and cooked template text in helper arguments.

use super::{held, ScopeVisitor};
use crate::embedded::helpers::SiteArg;
use oxc_ast::ast::{ObjectPropertyKind, PropertyKey};

pub(super) fn cooked_template(template: &oxc_ast::ast::TemplateLiteral<'_>) -> Option<String> {
    template.quasis.first()?.value.cooked.as_ref()?;
    Some(no_mistakes_ts_facts::ast::template_quasi_text(template.quasis.first()?).into_owned())
}

pub(super) fn object_literal(
    visitor: &ScopeVisitor<'_>,
    object: &oxc_ast::ast::ObjectExpression<'_>,
) -> Option<SiteArg> {
    // Properties evaluate in order before the call reads any of them, and
    // the snapshot model records no write: a mutation one carries rewrites
    // what a sibling's snapshot already recorded, and nothing connects the
    // write to the objects the siblings hold.
    if object.properties.iter().any(|property| {
        matches!(property, ObjectPropertyKind::ObjectProperty(property)
            if super::pattern_writes::contains_mutation(&property.value, visitor))
    }) {
        return None;
    }
    let mut props = Vec::with_capacity(object.properties.len());
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            return None;
        };
        if property.key.is_computed() {
            return None;
        }
        let key = match &property.key {
            PropertyKey::StaticIdentifier(ident) => ident.name.to_string(),
            PropertyKey::StaticStringLiteral(literal) => {
                no_mistakes_ts_facts::ast::js_literal(literal).into_owned()
            }
            _ => return None,
        };
        props.push((key, held(visitor, &property.value)?));
    }
    Some(SiteArg::Object(props.into()))
}

/// Exactly as an object literal's properties: a mutation one element
/// carries rewrites what a sibling's snapshot already recorded, and
/// nothing connects the write to the objects the siblings hold.
pub(super) fn array_literal(
    visitor: &ScopeVisitor<'_>,
    array: &oxc_ast::ast::ArrayExpression<'_>,
) -> Option<SiteArg> {
    if array.elements.iter().any(|element| {
        element
            .as_expression()
            .is_some_and(|element| super::pattern_writes::contains_mutation(element, visitor))
    }) {
        return None;
    }
    let mut items = Vec::with_capacity(array.elements.len());
    for element in &array.elements {
        items.push(held(visitor, element.as_expression()?)?);
    }
    Some(SiteArg::Array(items.into()))
}
