use crate::ast::js_literal;
use crate::codebase::playwright_hooks::UnresolvedPlaywrightCause;
use oxc_ast::ast::{
    ArrayExpressionElement, Expression, ObjectExpression, ObjectPropertyKind, PropertyKey,
};
use oxc_span::GetSpan;

pub fn property_expression<'a>(
    object: &'a ObjectExpression<'a>,
    name: &str,
) -> Option<&'a Expression<'a>> {
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            continue;
        };
        if property.key.is_computed() {
            continue;
        }
        if property_key_name(&property.key).as_deref() == Some(name) {
            return Some(&property.value);
        }
    }
    None
}

fn property_key_name(key: &PropertyKey<'_>) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(identifier) => Some(identifier.name.to_string()),
        PropertyKey::StaticStringLiteral(literal) => Some(js_literal(literal).into_owned()),
        _ => None,
    }
}

pub(super) fn array_element_object<'a>(
    element: &'a ArrayExpressionElement<'a>,
) -> Option<&'a ObjectExpression<'a>> {
    match element {
        ArrayExpressionElement::ObjectExpression(object) => Some(object),
        _ => None,
    }
}

pub(super) fn element_identifier_name<'a>(
    element: &'a ArrayExpressionElement<'a>,
) -> Option<&'a str> {
    match element.as_expression()?.get_inner_expression() {
        Expression::Identifier(id) => Some(id.name.as_str()),
        _ => None,
    }
}

pub(super) fn override_cause_at(
    root: &ObjectExpression<'_>,
    projects_expr: Option<&Expression<'_>>,
    span: oxc_span::Span,
) -> Option<(u32, UnresolvedPlaywrightCause)> {
    let Expression::ArrayExpression(array) = projects_expr?.get_inner_expression() else {
        return None;
    };
    if !array
        .elements
        .iter()
        .all(|el| matches!(el, ArrayExpressionElement::ObjectExpression(_)))
    {
        return None;
    }
    root.properties.iter().find_map(|property| match property {
        ObjectPropertyKind::SpreadProperty(p) if p.span() == span => {
            Some((span.start, UnresolvedPlaywrightCause::SpreadOverride))
        }
        ObjectPropertyKind::ObjectProperty(p) if p.span() == span => {
            Some((span.start, UnresolvedPlaywrightCause::ComputedKey))
        }
        ObjectPropertyKind::MethodProperty(p) if p.span() == span => {
            Some((span.start, UnresolvedPlaywrightCause::ComputedKey))
        }
        _ => None,
    })
}

pub fn may_override_selection(root: &ObjectExpression<'_>) -> bool {
    root.properties.iter().any(|property| match property {
        ObjectPropertyKind::SpreadProperty(_) => true,
        ObjectPropertyKind::ObjectProperty(p) => p.key.is_computed(),
        ObjectPropertyKind::MethodProperty(p) => p.key.is_computed(),
    })
}
