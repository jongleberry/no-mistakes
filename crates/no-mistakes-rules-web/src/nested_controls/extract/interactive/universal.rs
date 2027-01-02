//! Evaluation of universal interactive attributes (`role`, `tabIndex`, `contentEditable`).

use super::attrs::{
    attr_expr, bool_literal, find_prop, is_absent_like, static_string, uncertain, PropLookup,
};
use super::{interactive_role, Interactive, InteractiveStatus};
use oxc_ast::ast::{Expression, JSXOpeningElement, UnaryOperator};
use oxc_semantic::Scoping;

pub(super) fn check_role(
    tag: &'static str,
    opening: &JSXOpeningElement<'_>,
    scoping: &Scoping,
) -> Option<InteractiveStatus> {
    match find_prop(opening, &["role"], true) {
        PropLookup::Absent => None,
        PropLookup::Spread => uncertain(tag, "role"),
        PropLookup::Attr(attr)
            if is_absent_like(attr, scoping) || bool_literal(attr, scoping) == Some(false) =>
        {
            None
        }
        PropLookup::Attr(attr) => match static_string(attr) {
            Some(Some(val)) => val
                .split_ascii_whitespace()
                .find_map(interactive_role)
                .map(|r| InteractiveStatus::Definite(Interactive::Role(tag, r))),
            _ => uncertain(tag, "role"),
        },
    }
}

pub(super) fn check_tab_index(
    tag: &'static str,
    opening: &JSXOpeningElement<'_>,
    scoping: &Scoping,
) -> Option<InteractiveStatus> {
    match find_prop(opening, &["tabIndex", "tabindex"], true) {
        PropLookup::Absent => None,
        PropLookup::Spread => uncertain(tag, "tabIndex"),
        PropLookup::Attr(attr) if is_absent_like(attr, scoping) => None,
        PropLookup::Attr(attr) => {
            if let Some(expr) = attr_expr(attr).map(Expression::get_inner_expression) {
                if matches!(expr, Expression::NumericLiteral(_))
                    || matches!(expr, Expression::UnaryExpression(u)
                        if matches!(u.operator, UnaryOperator::UnaryNegation | UnaryOperator::UnaryPlus)
                            && matches!(u.argument.get_inner_expression(), Expression::NumericLiteral(_)))
                {
                    return Some(InteractiveStatus::Definite(Interactive::TabIndex(tag)));
                }
            }
            match static_string(attr) {
                Some(Some("")) => None,
                Some(Some(s)) if is_int_string(s) => {
                    Some(InteractiveStatus::Definite(Interactive::TabIndex(tag)))
                }
                _ => uncertain(tag, "tabIndex"),
            }
        }
    }
}

fn is_int_string(raw: &str) -> bool {
    let trimmed = raw.trim();
    let digits = trimmed.strip_prefix(['+', '-']).unwrap_or(trimmed);
    !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
}

pub(super) fn check_content_editable(
    tag: &'static str,
    opening: &JSXOpeningElement<'_>,
    scoping: &Scoping,
) -> Option<InteractiveStatus> {
    match find_prop(opening, &["contentEditable", "contenteditable"], true) {
        PropLookup::Absent => None,
        PropLookup::Spread => uncertain(tag, "contentEditable"),
        PropLookup::Attr(attr) => match bool_literal(attr, scoping) {
            Some(true) => Some(InteractiveStatus::Definite(Interactive::ContentEditable(
                tag,
            ))),
            Some(false) => None,
            None => match static_string(attr) {
                Some(Some(s))
                    if s.is_empty()
                        || s.eq_ignore_ascii_case("true")
                        || s.eq_ignore_ascii_case("plaintext-only") =>
                {
                    Some(InteractiveStatus::Definite(Interactive::ContentEditable(
                        tag,
                    )))
                }
                Some(Some(s))
                    if s.eq_ignore_ascii_case("false") || s.eq_ignore_ascii_case("inherit") =>
                {
                    None
                }
                _ => uncertain(tag, "contentEditable"),
            },
        },
    }
}
