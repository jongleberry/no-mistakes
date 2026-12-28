//! Object and array literal holder classification, one helper per shape.

use super::super::held;
use super::super::shaped::shaped_value;
use crate::embedded::helpers::program::exec::ops::SPREAD;
use crate::embedded::helpers::SiteArg;
use crate::embedded::walk::const_literals::Holder;
use crate::embedded::walk::ScopeVisitor;
use oxc_ast::ast::{
    ArrayExpression, ArrayExpressionElement, ObjectExpression, ObjectPropertyKind, PropertyKey,
};

pub(super) fn object_holder(
    visitor: &ScopeVisitor<'_>,
    object: &ObjectExpression<'_>,
) -> Option<Holder> {
    let shaped = |expr: &oxc_ast::ast::Expression<'_>| shaped_value(visitor, expr);
    let mut props = Vec::with_capacity(object.properties.len());
    let mut open = false;
    let mut fragment_shaped = false;
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            if let ObjectPropertyKind::SpreadProperty(spread) = property {
                if shaped(&spread.argument) {
                    fragment_shaped = true;
                }
            }
            open = true;
            // The spread marker stays in position: a property written
            // before it may survive, one written after is certain.
            let spread = match property {
                ObjectPropertyKind::SpreadProperty(spread) => held(visitor, &spread.argument),
                _ => None,
            };
            props.push((SPREAD.to_string(), spread.unwrap_or(SiteArg::Scalar)));
            continue;
        };
        if shaped(&property.value) {
            fragment_shaped = true;
        }
        let key = match &property.key {
            PropertyKey::StaticIdentifier(ident) if !property.key.is_computed() => {
                ident.name.to_string()
            }
            PropertyKey::StaticStringLiteral(literal) if !property.key.is_computed() => {
                no_mistakes_ts_facts::ast::js_literal(literal).into_owned()
            }
            _ => {
                open = true;
                // A computed key may overwrite a property written before
                // it, so it takes the spread marker with its value, the
                // same way an object spread does.
                props.push((
                    SPREAD.to_string(),
                    held(visitor, &property.value).unwrap_or(SiteArg::Scalar),
                ));
                continue;
            }
        };
        if let Some(arg) = held(visitor, &property.value) {
            props.push((key, arg));
        } else {
            // The key is present; only its value is not known.
            props.push((key, SiteArg::Hidden));
        }
    }
    if !fragment_shaped {
        return None;
    }
    // An accessor is code the analysis does not follow, and reading it
    // evaluates before whatever the read reorder reaches: what the object
    // holds is unproven rather than the classification the data properties
    // answer. A plain method only runs when something calls it, so it keeps
    // the spread marker exactly as before.
    let accessor = object.properties.iter().any(|property| {
        matches!(
            property,
            ObjectPropertyKind::MethodProperty(method)
                if matches!(method.kind, oxc_ast::ast::ObjectMethodKind::Get | oxc_ast::ast::ObjectMethodKind::Set)
        )
    });
    if accessor {
        return Some(Holder::Unreadable);
    }
    let arg = if open {
        SiteArg::OpenObject(props.into())
    } else {
        SiteArg::Object(props.into())
    };
    Some(Holder::Arg(arg))
}

pub(super) fn array_holder(
    visitor: &ScopeVisitor<'_>,
    array: &ArrayExpression<'_>,
) -> Option<Holder> {
    let shaped = |expr: &oxc_ast::ast::Expression<'_>| shaped_value(visitor, expr);
    let mut items = Vec::with_capacity(array.elements.len());
    let mut fragment_shaped = false;
    let mut open = false;
    for element in &array.elements {
        if let ArrayExpressionElement::SpreadElement(spread) = element {
            if shaped(&spread.argument) {
                fragment_shaped = true;
            }
            open = true;
            continue;
        }
        match element.as_expression() {
            Some(item) => {
                if shaped(item) {
                    fragment_shaped = true;
                }
                match held(visitor, item) {
                    Some(arg) => items.push(arg),
                    None => open = true,
                }
            }
            None => open = true,
        }
    }
    if !fragment_shaped {
        return None;
    }
    if open {
        // No spread-marker array exists, so the positions are not
        // provable; what is known is that it may hold a fragment.
        return Some(Holder::Arg(SiteArg::Hidden));
    }
    Some(Holder::Arg(SiteArg::Array(items.into())))
}
