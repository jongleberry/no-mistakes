//! Attribute lookup and tag-conditional checks for interactive descendants.

use super::{
    attr_matches, is_unshadowed_undefined, Interactive, InteractiveStatus, UncertainInteractive,
};
use oxc_ast::ast::{
    Expression, JSXAttribute, JSXAttributeItem, JSXAttributeValue, JSXOpeningElement,
};
use oxc_semantic::Scoping;

pub(super) enum PropLookup<'b, 'a> {
    Absent,
    Spread,
    Attr(&'b JSXAttribute<'a>),
}

pub(super) fn find_prop<'b, 'a>(
    opening: &'b JSXOpeningElement<'a>,
    names: &[&str],
    require_before_spread: bool,
) -> PropLookup<'b, 'a> {
    let mut saw_spread = false;
    for item in opening.attributes.iter().rev() {
        match item {
            JSXAttributeItem::SpreadAttribute(_) => {
                if !require_before_spread {
                    return PropLookup::Spread;
                }
                saw_spread = true;
            }
            JSXAttributeItem::Attribute(attr) if attr_matches(item, names) => {
                return if saw_spread {
                    PropLookup::Spread
                } else {
                    PropLookup::Attr(attr)
                };
            }
            _ => {}
        }
    }
    PropLookup::Absent
}

pub(super) fn static_string<'a>(attr: &'a JSXAttribute<'a>) -> Option<Option<&'a str>> {
    match &attr.value {
        None => None,
        Some(JSXAttributeValue::StringLiteral(s)) => s.value.as_str().map(Some),
        Some(JSXAttributeValue::ExpressionContainer(c)) => {
            match c.expression.as_expression()?.get_inner_expression() {
                Expression::StringLiteral(s) => s.value.as_str().map(Some),
                Expression::TemplateLiteral(t) if t.expressions.is_empty() => t
                    .quasis
                    .first()
                    .and_then(|q| q.value.cooked.as_ref()?.as_str())
                    .map(Some),
                Expression::NullLiteral(_) => Some(None),
                _ => None,
            }
        }
        _ => None,
    }
}

pub(super) fn attr_expr<'b, 'a>(attr: &'b JSXAttribute<'a>) -> Option<&'b Expression<'a>> {
    match &attr.value {
        Some(JSXAttributeValue::ExpressionContainer(c)) => c.expression.as_expression(),
        _ => None,
    }
}

pub(super) fn is_absent_like(attr: &JSXAttribute<'_>, scoping: &Scoping) -> bool {
    attr_expr(attr).is_some_and(|expr| {
        matches!(expr.get_inner_expression(), Expression::NullLiteral(_))
            || is_unshadowed_undefined(expr, scoping)
    })
}

pub(super) fn bool_literal(attr: &JSXAttribute<'_>, scoping: &Scoping) -> Option<bool> {
    match &attr.value {
        None => Some(true),
        Some(JSXAttributeValue::ExpressionContainer(c)) => {
            let expr = c.expression.as_expression()?.get_inner_expression();
            match expr {
                Expression::BooleanLiteral(b) => Some(b.value),
                Expression::NullLiteral(_) => Some(false),
                _ if is_unshadowed_undefined(expr, scoping) => Some(false),
                _ => None,
            }
        }
        _ => None,
    }
}

pub(super) fn uncertain(tag: &'static str, attr: &'static str) -> Option<InteractiveStatus> {
    Some(InteractiveStatus::Uncertain(UncertainInteractive {
        tag,
        attr,
    }))
}

pub(super) fn check_tag_conditional(
    tag: &'static str,
    opening: &JSXOpeningElement<'_>,
    scoping: &Scoping,
) -> Option<InteractiveStatus> {
    match tag {
        "input" => check_input(opening, scoping),
        "audio" | "video" => check_media(tag, opening, scoping),
        "area" => check_area(opening, scoping),
        "img" | "object" => check_use_map(tag, opening, scoping),
        _ => None,
    }
}

fn check_input(opening: &JSXOpeningElement<'_>, scoping: &Scoping) -> Option<InteractiveStatus> {
    match find_prop(opening, &["type"], false) {
        PropLookup::Absent => Some(InteractiveStatus::Definite(Interactive::Tag("input"))),
        PropLookup::Spread => uncertain("input", "type"),
        PropLookup::Attr(attr) if is_absent_like(attr, scoping) => {
            Some(InteractiveStatus::Definite(Interactive::Tag("input")))
        }
        PropLookup::Attr(attr) => match static_string(attr) {
            Some(Some(val)) if val.eq_ignore_ascii_case("hidden") => None,
            Some(Some(_)) => Some(InteractiveStatus::Definite(Interactive::Tag("input"))),
            _ => uncertain("input", "type"),
        },
    }
}

fn check_media(
    tag: &'static str,
    opening: &JSXOpeningElement<'_>,
    scoping: &Scoping,
) -> Option<InteractiveStatus> {
    match find_prop(opening, &["controls"], false) {
        PropLookup::Absent => None,
        PropLookup::Spread => uncertain(tag, "controls"),
        PropLookup::Attr(attr) => match bool_literal(attr, scoping) {
            Some(true) => Some(InteractiveStatus::Definite(Interactive::TagAttr(
                tag, "controls",
            ))),
            Some(false) => None,
            None => uncertain(tag, "controls"),
        },
    }
}

fn check_area(opening: &JSXOpeningElement<'_>, scoping: &Scoping) -> Option<InteractiveStatus> {
    match find_prop(opening, &["href"], false) {
        PropLookup::Absent => None,
        PropLookup::Spread => uncertain("area", "href"),
        PropLookup::Attr(attr) if is_absent_like(attr, scoping) => None,
        PropLookup::Attr(attr) => match static_string(attr) {
            Some(Some(_)) => Some(InteractiveStatus::Definite(Interactive::TagAttr(
                "area", "href",
            ))),
            _ => uncertain("area", "href"),
        },
    }
}

fn check_use_map(
    tag: &'static str,
    opening: &JSXOpeningElement<'_>,
    scoping: &Scoping,
) -> Option<InteractiveStatus> {
    match find_prop(opening, &["useMap", "usemap"], false) {
        PropLookup::Absent => None,
        PropLookup::Spread => uncertain(tag, "useMap"),
        PropLookup::Attr(attr)
            if is_absent_like(attr, scoping) || bool_literal(attr, scoping) == Some(false) =>
        {
            None
        }
        PropLookup::Attr(attr) => match static_string(attr) {
            Some(Some("")) => None,
            Some(Some(_)) => Some(InteractiveStatus::Definite(Interactive::TagAttr(
                tag, "useMap",
            ))),
            _ => uncertain(tag, "useMap"),
        },
    }
}
