use super::super::super::simple_callee_name;
use oxc_ast::ast::{Expression, ObjectPropertyKind};

fn frozen_argument_plain<'a>(expr: &'a Expression<'a>) -> Option<&'a Expression<'a>> {
    let Expression::CallExpression(call) = expr else {
        return None;
    };
    if call.optional
        || call.type_arguments.is_some()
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

fn unwidened_inner<'a>(expr: &'a Expression<'a>) -> Option<&'a Expression<'a>> {
    match expr {
        Expression::ParenthesizedExpression(inner) => Some(&inner.expression),
        Expression::TSSatisfiesExpression(satisfies) => Some(&satisfies.expression),
        Expression::TSNonNullExpression(non_null) => Some(&non_null.expression),
        Expression::TSAsExpression(_) => is_as_const(expr),
        _ => None,
    }
}

pub(super) fn static_key_object(expr: &Expression<'_>, object_builtin_visible: bool) -> bool {
    object_shape(expr, object_builtin_visible, false)
}

pub(super) fn const_object(expr: &Expression<'_>) -> bool {
    match expr {
        Expression::ParenthesizedExpression(inner) => const_object(&inner.expression),
        Expression::TSSatisfiesExpression(satisfies) => const_object(&satisfies.expression),
        Expression::TSNonNullExpression(non_null) => const_object(&non_null.expression),
        Expression::TSAsExpression(_) => {
            is_as_const(expr).is_some_and(|inner| object_shape(inner, false, true))
        }
        _ => frozen_argument_plain(expr).is_some_and(const_object),
    }
}

fn object_shape(
    expr: &Expression<'_>,
    object_builtin_visible: bool,
    require_const_values: bool,
) -> bool {
    if let Some(inner) = unwidened_inner(expr) {
        return object_shape(inner, object_builtin_visible, require_const_values);
    }
    if object_builtin_visible {
        if let Some(inner) = frozen_argument_plain(expr) {
            return object_shape(inner, true, require_const_values);
        }
    }
    plain_static_key_object(expr, require_const_values)
}

fn plain_static_key_object(expr: &Expression<'_>, require_const_values: bool) -> bool {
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
                && (!require_const_values
                    || (!property.shorthand && unwidened_literal_string(&property.value)))
        })
}

fn unwidened_literal_string(expr: &Expression<'_>) -> bool {
    if let Some(inner) = unwidened_inner(expr) {
        return unwidened_literal_string(inner);
    }
    match expr {
        Expression::StringLiteral(_) => true,
        Expression::TemplateLiteral(template) => template.expressions.is_empty(),
        _ => false,
    }
}
