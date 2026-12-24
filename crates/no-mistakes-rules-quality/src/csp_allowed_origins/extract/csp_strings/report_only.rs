//! `Content-Security-Policy-Report-Only` values. The browser enforces nothing
//! from them, so they neither allow nor forbid an origin.
use super::detect::{is_report_only_header_name, property_key_text};
use super::eval::eval_static_string;
use super::{CollectedOrigins, CspExprResult};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrayExpression, AssignmentTarget, CallExpression, Expression, ObjectExpression,
    ObjectProperty, ObjectPropertyKind,
};

/// Counts a report-only header, whose value is then read by nothing else.
pub(in super::super) fn report_only_result(
    is_report_only: bool,
    out: &mut CollectedOrigins,
) -> CspExprResult {
    if !is_report_only {
        return CspExprResult::Ignored;
    }
    out.csp_report_only += 1;
    CspExprResult::Resolved
}

fn names_report_only(expr: &Expression<'_>) -> bool {
    eval_static_string(expr).is_some_and(|name| is_report_only_header_name(&name))
}

/// `{ key: "<header>", value: ... }`, where the name can also be in `name` or,
/// as in the AWS CDK, in `header`.
pub(super) fn object_is_report_only(obj: &ObjectExpression<'_>) -> bool {
    properties(obj).any(|prop| {
        static_key(prop).is_some_and(|key| {
            ["key", "name", "header"]
                .iter()
                .any(|n| key.eq_ignore_ascii_case(n))
        }) && names_report_only(&prop.value)
    })
}

/// `"<header>": ...` in an object that can also set other headers.
pub(in super::super) fn property_is_report_only(prop: &ObjectProperty<'_>) -> bool {
    static_key(prop).is_some_and(|key| is_report_only_header_name(&key))
}

pub(super) fn object_has_report_only(obj: &ObjectExpression<'_>) -> bool {
    object_is_report_only(obj) || properties(obj).any(property_is_report_only)
}

/// `headers.set("<header>", ...)`.
pub(super) fn call_is_report_only(call: &CallExpression<'_>) -> bool {
    call.arguments.len() > 1
        && call.arguments[0]
            .as_expression()
            .is_some_and(names_report_only)
}

/// `headers["<header>"] = ...` or `headers["<header>"].value = ...`.
pub(in super::super) fn target_is_report_only(target: &AssignmentTarget<'_>) -> bool {
    match target {
        AssignmentTarget::ComputedMemberExpression(member) => {
            names_report_only(&member.expression) || reads_report_only(&member.object)
        }
        AssignmentTarget::StaticMemberExpression(member) => reads_report_only(&member.object),
        _ => false,
    }
}

fn reads_report_only(object: &Expression<'_>) -> bool {
    match unwrap_ts_wrappers(object) {
        Expression::ComputedMemberExpression(member) => names_report_only(&member.expression),
        _ => false,
    }
}

/// `["<header>", ...]`, one pair of a header list.
pub(super) fn array_is_report_only(array: &ArrayExpression<'_>) -> bool {
    array.elements.len() == 2
        && array.elements[0]
            .as_expression()
            .is_some_and(names_report_only)
}

fn properties<'a>(obj: &'a ObjectExpression<'a>) -> impl Iterator<Item = &'a ObjectProperty<'a>> {
    obj.properties.iter().filter_map(|prop| match prop {
        ObjectPropertyKind::ObjectProperty(prop) => Some(&**prop),
        _ => None,
    })
}

fn static_key<'a>(prop: &'a ObjectProperty<'a>) -> Option<std::borrow::Cow<'a, str>> {
    (!prop.key.is_computed())
        .then(|| property_key_text(&prop.key))
        .flatten()
}
