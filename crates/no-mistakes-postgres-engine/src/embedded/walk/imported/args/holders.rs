//! `const` objects and arrays in variables, classified once at the declaration.
//!
//! A variable that holds a SQL fragment, itself or in an object or array,
//! must not reach a helper as a plain value: the helper's tag may write the
//! fragment into the text. The classification is the one an inline argument
//! gets, with a spread read as a [`SiteArg::OpenObject`], so that the
//! helper's own text decides whether the value is a fragment there.
//!
//! Only a value with something in it that looks like a fragment is recorded
//! at all. A spread or an element that cannot be classified alone is what the
//! plain walk calls a scalar, and recording it would poison every later use
//! of the variable, however plain its values are. Where a recorded holder has
//! a part whose text is not known, that part is a [`SiteArg::Hidden`]: a tag
//! that binds every value still reads the query, and only a tag that may
//! write a fragment into the text refuses it.

use super::held;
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
    let shaped = |expr: &Expression<'_>| {
        holds_fragment(
            expr,
            false,
            &mut |name| tag_shadowed(name, visitor),
            visitor.functions.imported_sql_tags(),
        )
    };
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
        _ => None,
    }
}

/// Only a closed holder establishes which value the property selects.
pub(super) fn selected(object: SiteArg, name: &str) -> Option<SiteArg> {
    let SiteArg::Object(fields) = object else {
        return None;
    };
    fields
        .into_iter()
        .rev()
        .find(|(key, _)| key == name)
        .map(|(_, arg)| arg)
}

pub(super) fn member(
    visitor: &ScopeVisitor<'_>,
    expression: &Expression<'_>,
    member: &oxc_ast::ast::StaticMemberExpression<'_>,
) -> Option<SiteArg> {
    match super::value(visitor, &member.object, false) {
        Some(object) => selected(object, member.property.name.as_str())
            .or_else(|| super::scalar(visitor, expression)),
        None => {
            // Only a lexical read can recover a plain sibling after the parent
            // failed. An unsupported inline expression has no binding to check.
            let read = crate::embedded::tags::fragments::Read::of(expression)?;
            // A poisoned holder has newer writes than its lexical initializer.
            if read.called
                || matches!(
                    visitor
                        .literal_objects
                        .holder(&visitor.scopes, read.root.name.as_str()),
                    Some(None)
                )
            {
                return None;
            }
            super::scalar(visitor, expression)
        }
    }
}
