use super::call_shapes::callee_static_member_name;
use crate::ast::js_literal;

use crate::ast;
use crate::facts::text::{normalize_locator_text, LocatorKind, PlaywrightTextLocator};
use options::{object_bool_property, object_has_unsupported_role_filters, BoolProperty};
use oxc_ast::ast::{Argument, CallExpression, Expression, ObjectPropertyKind, PropertyKey};

mod options;

pub(super) fn extract_text_locator_call(
    call: &CallExpression<'_>,
    semantic: &oxc_semantic::Semantic<'_>,
) -> Option<PlaywrightTextLocator> {
    let method = callee_static_member_name(&call.callee)?;
    match method {
        "getByText" => simple_locator(call, semantic, LocatorKind::Text, "getByText"),
        "getByLabel" => simple_locator(call, semantic, LocatorKind::Label, "getByLabel"),
        "getByPlaceholder" => {
            simple_locator(call, semantic, LocatorKind::Placeholder, "getByPlaceholder")
        }
        "getByAltText" => simple_locator(call, semantic, LocatorKind::Alt, "getByAltText"),
        "getByTitle" => simple_locator(call, semantic, LocatorKind::Title, "getByTitle"),
        "getByRole" => role_locator(call, semantic),
        _ => None,
    }
}

fn simple_locator(
    call: &CallExpression<'_>,
    semantic: &oxc_semantic::Semantic<'_>,
    kind: LocatorKind,
    method: &str,
) -> Option<PlaywrightTextLocator> {
    let exact = match call.arguments.get(1) {
        Some(argument) if !matches!(argument, Argument::ObjectExpression(_)) => return None,
        Some(argument) => match object_bool_property(argument, "exact") {
            BoolProperty::Unknown => return None,
            BoolProperty::Value(exact) => exact,
            BoolProperty::Missing => false,
        },
        None => false,
    };
    text_arg(call.arguments.first()?, semantic).map(|text| PlaywrightTextLocator {
        kind,
        role: None,
        locator: format!("{method}({text})"),
        text,
        exact,
        include_hidden: false,
    })
}

fn role_locator(
    call: &CallExpression<'_>,
    semantic: &oxc_semantic::Semantic<'_>,
) -> Option<PlaywrightTextLocator> {
    let role = text_arg(call.arguments.first()?, semantic)?;
    let options = call.arguments.get(1)?;
    if object_has_unsupported_role_filters(options) {
        return None;
    }
    let name = object_string_property(options, "name", semantic)?;
    let exact = match object_bool_property(options, "exact") {
        BoolProperty::Unknown => return None,
        BoolProperty::Value(exact) => exact,
        BoolProperty::Missing => false,
    };
    let include_hidden = match object_bool_property(options, "includeHidden") {
        BoolProperty::Unknown => return None,
        BoolProperty::Value(include_hidden) => include_hidden,
        BoolProperty::Missing => false,
    };
    Some(PlaywrightTextLocator {
        kind: LocatorKind::Role,
        role: Some(role.clone()),
        locator: format!("getByRole({role}, name: {name})"),
        text: name,
        exact,
        include_hidden,
    })
}

fn text_arg(argument: &Argument<'_>, semantic: &oxc_semantic::Semantic<'_>) -> Option<String> {
    let value = expression_string(argument.as_expression()?, semantic)?;
    normalize_locator_text(&value)
}

fn object_string_property(
    argument: &Argument<'_>,
    name: &str,
    semantic: &oxc_semantic::Semantic<'_>,
) -> Option<String> {
    let Argument::ObjectExpression(object) = argument else {
        return None;
    };
    let mut value = None;
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            continue;
        };
        if property.key.is_computed() || property_key_name(&property.key).as_deref() != Some(name) {
            continue;
        }
        value = expression_string(&property.value, semantic)
            .and_then(|text| normalize_locator_text(&text));
    }
    value
}

fn expression_string(
    expression: &Expression<'_>,
    semantic: &oxc_semantic::Semantic<'_>,
) -> Option<String> {
    match no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(expression) {
        Expression::Identifier(id) => {
            let symbol = semantic
                .scoping()
                .get_reference(id.reference_id.get()?)
                .symbol_id()?;
            let (end, value) = crate::playwright_urls::constants::const_string(semantic, symbol)?;
            (end <= id.span.start).then_some(value)
        }
        Expression::StringLiteral(literal) => Some(js_literal(literal).into_owned()),
        Expression::TemplateLiteral(template) if template.expressions.is_empty() => {
            Some(ast::template_literal_text(template, semantic.source_text()))
        }
        _ => None,
    }
}

fn property_key_name<'a>(key: &PropertyKey<'a>) -> Option<std::borrow::Cow<'a, str>> {
    match key {
        PropertyKey::StaticIdentifier(identifier) => {
            Some(std::borrow::Cow::Borrowed(identifier.name.as_str()))
        }
        PropertyKey::StaticStringLiteral(literal) | PropertyKey::StringLiteral(literal) => {
            Some(js_literal(literal))
        }
        _ => None,
    }
}
