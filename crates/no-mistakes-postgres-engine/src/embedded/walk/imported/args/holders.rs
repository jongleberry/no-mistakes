//! `const` objects and arrays in variables, classified once at the declaration.
//!
//! A variable that holds a SQL fragment, itself or in an object or array,
//! must not reach a helper as a plain value: the helper's tag may write the
//! fragment into the text. The classification is the one an inline argument
//! gets, with a spread read as a [`SiteArg::OpenObject`], so that the
//! helper's own text decides whether the value is a fragment there.
//!
//! Only a value with something in it that looks like a fragment is recorded
//! at all: recording a plain one would poison every later use of the variable.
//! Where a recorded holder has a part whose text is not known, that part is a
//! [`SiteArg::Hidden`]: a tag that binds every value still reads the query,
//! and only a tag that may write a fragment into the text refuses it.

use super::held;
use super::holder_arms::{arm_value, merge_arms};
pub(in crate::embedded::walk) use super::holder_arms::{merge_assigned, note_destructured};
use crate::embedded::helpers::program::exec::ops::SPREAD;
use crate::embedded::helpers::SiteArg;
use crate::embedded::tags::fragments::holds_fragment;
use crate::embedded::walk::const_literals::Holder;
use crate::embedded::walk::resolve::compose::tag_shadowed;
use crate::embedded::walk::ScopeVisitor;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{ArrayExpressionElement, Expression, ObjectPropertyKind, PropertyKey};

/// The holder entry for a `const` object or array initializer, when something
/// in the value looks like a fragment. Plain values stay unrecorded, so an
/// options bag of numbers keeps reaching helpers as the scalar it is.
pub(in crate::embedded::walk) fn const_holder(
    visitor: &ScopeVisitor<'_>,
    init: &Expression<'_>,
) -> Option<Holder> {
    let shaped = |expr: &Expression<'_>| shaped_value(visitor, expr);
    match unwrap_ts_wrappers(init) {
        Expression::ObjectExpression(object) => {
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
                        ObjectPropertyKind::SpreadProperty(spread) => {
                            held(visitor, &spread.argument)
                        }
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
            let arg = if open {
                SiteArg::OpenObject(props)
            } else {
                SiteArg::Object(props)
            };
            Some(Holder::Arg(arg))
        }
        Expression::ArrayExpression(array) => {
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
            Some(Holder::Arg(SiteArg::Array(items)))
        }
        // A copy of a variable holds exactly what its original does, and an
        // imported name is what its export is, which the completion settles.
        Expression::Identifier(ident) => {
            match visitor
                .literal_objects
                .holder(&visitor.scopes, ident.name.as_str())
            {
                Some(Some(arg)) => Some(Holder::Arg(arg)),
                Some(None) => Some(Holder::Unreadable),
                None => visitor
                    .imported_names
                    .contains(ident.name.as_str())
                    .then(|| Holder::Arg(SiteArg::Imported(ident.name.to_string()))),
            }
        }
        // Each arm may be the object: what they agree on is certain, anything
        // else is hidden rather than bound as a plain scalar.
        Expression::ConditionalExpression(conditional) => {
            if !shaped(&conditional.consequent) && !shaped(&conditional.alternate) {
                return None;
            }
            let then = arm_value(visitor, &conditional.consequent)?;
            let otherwise = arm_value(visitor, &conditional.alternate)?;
            Some(Holder::Arg(merge_arms(then, otherwise)))
        }
        _ => None,
    }
}

fn shaped_value(visitor: &ScopeVisitor<'_>, expr: &Expression<'_>) -> bool {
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
            visitor.imported_names.contains(ident.name.as_str())
                && !visitor.shadowed_locally(ident.name.as_str())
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
