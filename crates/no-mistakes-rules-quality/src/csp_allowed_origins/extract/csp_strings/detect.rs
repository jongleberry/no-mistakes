use super::super::super::CspDirective;
pub(super) use super::super::header_name::{is_csp_header_name, is_report_only_header_name};
use super::eval::eval_static_string;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrayExpression, CallExpression, Expression, ObjectExpression, ObjectPropertyKind, PropertyKey,
};

pub(super) fn is_csp_directive_name(text: &str) -> bool {
    CspDirective::parse(text).is_some()
}

pub(in crate::csp_allowed_origins) fn is_static_csp_policy_string(text: &str) -> bool {
    text.split([',', ';']).any(|part| {
        let mut tokens = part.split_whitespace();
        let Some(name) = tokens.next() else {
            return false;
        };
        CspDirective::parse(name).is_some() && tokens.next().is_some()
    })
}

pub(in super::super) fn is_csp_identifier(name: &str) -> bool {
    let words = split_identifier_words(name);
    words.iter().any(|word| word == "csp")
        || words
            .windows(3)
            .any(|win| win == ["content", "security", "policy"])
}

pub(in super::super) fn is_header_identifier(name: &str) -> bool {
    split_identifier_words(name)
        .iter()
        .any(|word| word == "header" || word == "headers")
}

fn split_identifier_words(name: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    let chars: Vec<char> = name.chars().collect();
    for (idx, &ch) in chars.iter().enumerate() {
        if !ch.is_ascii_alphanumeric() {
            if !current.is_empty() {
                words.push(std::mem::take(&mut current));
            }
            continue;
        }
        let prev_lower = idx > 0 && chars[idx - 1].is_ascii_lowercase();
        let next_lower = idx + 1 < chars.len() && chars[idx + 1].is_ascii_lowercase();
        if ch.is_ascii_uppercase() && !current.is_empty() && (prev_lower || next_lower) {
            words.push(std::mem::take(&mut current));
        }
        current.push(ch.to_ascii_lowercase());
    }
    if !current.is_empty() {
        words.push(current);
    }
    words
}

pub(super) fn property_key_text<'a>(key: &'a PropertyKey<'a>) -> Option<std::borrow::Cow<'a, str>> {
    match key {
        PropertyKey::StaticStringLiteral(lit) => Some(no_mistakes_ts_facts::ast::js_literal(lit)),
        PropertyKey::StaticIdentifier(ident) => {
            Some(std::borrow::Cow::Borrowed(ident.name.as_str()))
        }
        _ => None,
    }
}

pub(super) fn object_is_csp_source_map(obj: &ObjectExpression<'_>) -> bool {
    obj.properties.iter().any(|prop| match prop {
        ObjectPropertyKind::ObjectProperty(prop) => {
            !prop.key.is_computed()
                && property_key_text(&prop.key)
                    .is_some_and(|key| CspDirective::parse(key.trim()).is_some())
        }
        ObjectPropertyKind::MethodProperty(_) => false,
        ObjectPropertyKind::SpreadProperty(_) => false,
    })
}

pub(super) fn csp_header_object_value<'a>(
    obj: &'a ObjectExpression<'a>,
) -> Option<&'a Expression<'a>> {
    let mut has_csp_key_field = false;
    let mut value_field = None;
    for prop in &obj.properties {
        let ObjectPropertyKind::ObjectProperty(prop) = prop else {
            continue;
        };
        if prop.key.is_computed() {
            continue;
        }
        let Some(key) = property_key_text(&prop.key) else {
            continue;
        };
        if is_csp_header_name(&key) {
            return Some(&prop.value);
        }
        if key.eq_ignore_ascii_case("key") || key.eq_ignore_ascii_case("name") {
            if eval_static_string(&prop.value).is_some_and(|val| is_csp_header_name(&val)) {
                has_csp_key_field = true;
            }
        } else if key.eq_ignore_ascii_case("value") {
            value_field = Some(&prop.value);
        }
    }
    has_csp_key_field.then_some(value_field).flatten()
}

pub(super) fn call_has_csp_callee(call: &CallExpression<'_>) -> bool {
    match unwrap_ts_wrappers(&call.callee) {
        Expression::Identifier(id) => is_csp_identifier(id.name.as_str()),
        Expression::StaticMemberExpression(member) => {
            is_csp_identifier(member.property.name.as_str())
        }
        _ => false,
    }
}

/// The array of `[...].join(...)`, and whether all of its elements are joined.
pub(super) fn joined_array<'a>(
    call: &'a CallExpression<'a>,
) -> Option<(&'a ArrayExpression<'a>, bool)> {
    match unwrap_ts_wrappers(&call.callee) {
        Expression::StaticMemberExpression(member)
            if !member.optional && member.property.name.as_str() == "join" =>
        {
            unwrap_join_array_target(&member.object)
        }
        _ => None,
    }
}

pub(super) fn unwrap_join_array_target<'a>(
    expr: &'a Expression<'a>,
) -> Option<(&'a ArrayExpression<'a>, bool)> {
    let inner = unwrap_ts_wrappers(expr);
    if let Some(array) = unwrap_array_expr(inner) {
        return Some((array, true));
    }
    if let Expression::CallExpression(call) = inner {
        let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
            return None;
        };
        if member.optional || member.property.name.as_str() != "filter" {
            return None;
        }
        return unwrap_array_expr(&member.object).map(|array| (array, false));
    }
    None
}

fn unwrap_array_expr<'a>(expr: &'a Expression<'a>) -> Option<&'a ArrayExpression<'a>> {
    match unwrap_ts_wrappers(expr) {
        Expression::ArrayExpression(array) => Some(array),
        Expression::CallExpression(call) if is_object_freeze_call(call) => {
            match unwrap_ts_wrappers(call.arguments[0].as_expression()?) {
                Expression::ArrayExpression(array) => Some(array),
                _ => None,
            }
        }
        _ => None,
    }
}

fn is_object_freeze_call(call: &CallExpression<'_>) -> bool {
    if call.arguments.len() != 1 {
        return false;
    }
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return false;
    };
    !member.optional
        && member.property.name.as_str() == "freeze"
        && matches!(
            unwrap_ts_wrappers(&member.object),
            Expression::Identifier(id) if id.name.as_str() == "Object"
        )
}
