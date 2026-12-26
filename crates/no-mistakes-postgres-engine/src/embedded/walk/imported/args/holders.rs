//! `const` objects and arrays in variables, classified once at the declaration.
//!
//! A variable holding a SQL fragment, itself or in an object or array, must
//! not reach a helper as a plain value: the helper's tag may write it into the
//! text. The classification is the one an inline argument gets, with a spread
//! read as a [`SiteArg::OpenObject`], so the helper's text decides.
//! Only a value with something in it that looks like a fragment is recorded at
//! all: recording a plain one would poison every later use of the variable. A
//! part whose text is not known is a [`SiteArg::Hidden`]: a tag binding every
//! value still reads the query, only one writing a fragment into the text
//! refuses it.

use super::held;
use super::holder_arms::{arm_value, merge_arms};
use super::shaped::shaped_value;

pub(in crate::embedded::walk) use super::assigned::merge_assigned;
pub(in crate::embedded::walk) use super::capture_guard::captured_read;
pub(in crate::embedded::walk) use super::holder_copy::note_visited_holder;
use crate::embedded::helpers::program::exec::ops::SPREAD;
use crate::embedded::helpers::SiteArg;
use crate::embedded::walk::const_literals::Holder;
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
                // Copying inside a nested function reads the source across a
                // boundary exactly as using it there would: the guard belongs
                // to the copy, since the later use of the local cannot know.
                Some(Some(arg)) => Some(Holder::Arg(
                    captured_read(visitor, ident.name.as_str(), ident.span.start, Some(arg))
                        .unwrap_or(SiteArg::Hidden),
                )),
                Some(None) => Some(Holder::Unreadable),
                // A parameter or local binding shadows the import: the copy
                // records the local's value, never the exporting module's.
                None => (visitor.imported_names.contains(ident.name.as_str())
                    && !visitor.shadowed_locally(ident.name.as_str()))
                .then(|| Holder::Arg(SiteArg::Imported(ident.name.to_string()))),
            }
        }
        // Each arm may be the object: what they agree on is certain, anything
        // else is hidden rather than bound as a plain scalar.
        Expression::ConditionalExpression(conditional) => {
            if !shaped(&conditional.consequent) && !shaped(&conditional.alternate) {
                return None;
            }
            // An arm without a fragment shape is proven plain, but the other
            // may still be the one — the union is unproven, so it merges as
            // hidden rather than dropping the holder whole.
            let hidden = || SiteArg::Hidden;
            match (
                arm_value(visitor, &conditional.consequent),
                arm_value(visitor, &conditional.alternate),
            ) {
                (Some(then), Some(otherwise)) => Some(Holder::Arg(merge_arms(then, otherwise))),
                (Some(then), None) => Some(Holder::Arg(merge_arms(then, hidden()))),
                (None, Some(otherwise)) => Some(Holder::Arg(merge_arms(hidden(), otherwise))),
                // The shape check above guarantees one arm looked like a
                // fragment; when neither yields a value that shape could not
                // be read, which is hidden too.
                (None, None) => Some(Holder::Arg(SiteArg::Hidden)),
            }
        }
        _ => None,
    }
}
