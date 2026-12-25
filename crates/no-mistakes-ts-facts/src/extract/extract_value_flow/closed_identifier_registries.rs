use super::super::super::simple_callee_name;
use super::{literal_string, plain_call, RegistryKind};
use oxc_ast::ast::{
    ArrayExpression, Expression, NewExpression, ObjectExpression, ObjectPropertyKind,
};

pub(super) fn registry(expr: &Expression<'_>) -> Option<(RegistryKind, Vec<String>)> {
    let expr = crate::syntax_helpers::unwrap_ts_wrappers(expr);
    if let Some(inner) = frozen_argument(expr) {
        return registry(inner);
    }
    match expr {
        Expression::ObjectExpression(object) => {
            object_keys(object).map(|keys| (RegistryKind::Object, keys))
        }
        Expression::ArrayExpression(array) => string_elements(array)
            .map(|keys| (RegistryKind::Array, keys))
            .or_else(|| metadata_elements(array).map(|keys| (RegistryKind::MetadataArray, keys))),
        Expression::NewExpression(new) => constructed(new),
        _ => None,
    }
}

fn metadata_elements(array: &ArrayExpression<'_>) -> Option<Vec<String>> {
    let mut common: Option<Vec<String>> = None;
    for element in &array.elements {
        let Expression::ObjectExpression(object) =
            crate::syntax_helpers::unwrap_ts_wrappers(element.as_expression()?)
        else {
            return None;
        };
        let keys = object_keys(object)?;
        common = Some(common.map_or_else(
            || keys.clone(),
            |previous| {
                previous
                    .into_iter()
                    .filter(|key| keys.contains(key))
                    .collect()
            },
        ));
    }
    common.filter(|keys| !keys.is_empty())
}

pub(super) fn frozen_argument<'a>(expr: &'a Expression<'a>) -> Option<&'a Expression<'a>> {
    let call = plain_call(expr)?;
    if simple_callee_name(&call.callee).as_deref() != Some("Object.freeze")
        || call.arguments.len() != 1
    {
        return None;
    }
    call.arguments[0].as_expression()
}

fn frozen_argument_plain<'a>(expr: &'a Expression<'a>) -> Option<&'a Expression<'a>> {
    let Expression::CallExpression(call) = expr else {
        return None;
    };
    if call.optional
        || simple_callee_name(&call.callee).as_deref() != Some("Object.freeze")
        || call.arguments.len() != 1
    {
        return None;
    }
    call.arguments[0].as_expression()
}

fn is_as_const<'a>(expr: &'a Expression<'a>) -> Option<&'a Expression<'a>> {
    let Expression::TSAsExpression(assertion) = expr else {
        return None;
    };
    let oxc_ast::ast::TSType::TSTypeReference(reference) = &assertion.type_annotation else {
        return None;
    };
    (super::super::super::type_reference_name(reference).as_deref() == Some("const"))
        .then_some(&assertion.expression)
}

pub(super) fn static_key_object(expr: &Expression<'_>, object_builtin_visible: bool) -> bool {
    match expr {
        Expression::ParenthesizedExpression(inner) => {
            static_key_object(&inner.expression, object_builtin_visible)
        }
        Expression::TSSatisfiesExpression(satisfies) => {
            static_key_object(&satisfies.expression, object_builtin_visible)
        }
        Expression::TSNonNullExpression(non_null) => {
            static_key_object(&non_null.expression, object_builtin_visible)
        }
        Expression::TSAsExpression(_) => {
            is_as_const(expr).is_some_and(|inner| static_key_object(inner, object_builtin_visible))
        }
        _ if object_builtin_visible => {
            if let Some(inner) = frozen_argument_plain(expr) {
                return static_key_object(inner, true);
            }
            plain_static_key_object(expr)
        }
        _ => plain_static_key_object(expr),
    }
}

pub(super) fn const_object(expr: &Expression<'_>) -> bool {
    match expr {
        Expression::ParenthesizedExpression(inner) => const_object(&inner.expression),
        Expression::TSSatisfiesExpression(satisfies) => const_object(&satisfies.expression),
        Expression::TSAsExpression(_) => {
            is_as_const(expr).is_some_and(|inner| static_key_object(inner, true))
        }
        _ => frozen_argument_plain(expr).is_some_and(const_object),
    }
}

fn plain_static_key_object(expr: &Expression<'_>) -> bool {
    let Expression::ObjectExpression(object) = expr else {
        return false;
    };
    !object.properties.is_empty()
        && object.properties.iter().all(|property| {
            let ObjectPropertyKind::ObjectProperty(property) = property else {
                return false;
            };
            !property.key.is_computed()
                && crate::syntax_helpers::static_property_key_name(&property.key)
                    .is_some_and(|key| key != "__proto__")
        })
}

fn object_keys(object: &ObjectExpression<'_>) -> Option<Vec<String>> {
    let mut keys = Vec::new();
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            return None;
        };
        if property.shorthand || property.key.is_computed() {
            return None;
        }
        let key = crate::syntax_helpers::static_property_key_name(&property.key)?;
        if key == "__proto__" {
            return None;
        }
        literal_string(&property.value)?;
        keys.push(key.into_owned());
    }
    (!keys.is_empty()).then_some(keys)
}

fn string_elements(array: &ArrayExpression<'_>) -> Option<Vec<String>> {
    let mut values = Vec::new();
    for element in &array.elements {
        values.push(literal_string(element.as_expression()?)?);
    }
    (!values.is_empty()).then_some(values)
}

fn constructed(new: &NewExpression<'_>) -> Option<(RegistryKind, Vec<String>)> {
    if new.arguments.len() != 1 {
        return None;
    }
    let name = simple_callee_name(&new.callee)?;
    let Expression::ArrayExpression(array) =
        crate::syntax_helpers::unwrap_ts_wrappers(new.arguments[0].as_expression()?)
    else {
        return None;
    };
    match name.as_str() {
        "Map" => map_values(array).map(|keys| (RegistryKind::Map, keys)),
        "Set" => string_elements(array).map(|keys| (RegistryKind::Set, keys)),
        _ => None,
    }
}

fn map_values(array: &ArrayExpression<'_>) -> Option<Vec<String>> {
    let mut values = Vec::new();
    for element in &array.elements {
        let Expression::ArrayExpression(pair) =
            crate::syntax_helpers::unwrap_ts_wrappers(element.as_expression()?)
        else {
            return None;
        };
        if pair.elements.len() != 2 {
            return None;
        }
        literal_string(pair.elements[0].as_expression()?)?;
        values.push(literal_string(pair.elements[1].as_expression()?)?);
    }
    (!values.is_empty()).then_some(values)
}
