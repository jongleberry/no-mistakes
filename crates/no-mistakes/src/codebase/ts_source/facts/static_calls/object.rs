//! The properties an argument holds when the call runs.

use super::bindings::Bindings;
use super::{CallArgument, ObjectEntry, PropertyValue};
use oxc_ast::ast::{Expression, ObjectMethodKind, ObjectProperty, ObjectPropertyKind, PropertyKey};

pub(super) fn argument<'a>(
    bindings: &mut Bindings<'_, 'a>,
    expression: &'a Expression<'a>,
) -> CallArgument {
    match expression.get_inner_expression() {
        Expression::ObjectExpression(object) => CallArgument::Object(
            object
                .properties
                .iter()
                .map(|entry| match entry {
                    ObjectPropertyKind::SpreadProperty(_) => ObjectEntry::Spread,
                    ObjectPropertyKind::ObjectProperty(property) => entry_of(bindings, property),
                    ObjectPropertyKind::MethodProperty(method) => ObjectEntry::Property {
                        key: key_of(bindings, &method.key),
                        value: match method.kind {
                            ObjectMethodKind::Method => PropertyValue::Method,
                            ObjectMethodKind::Get => PropertyValue::Getter,
                            ObjectMethodKind::Set => PropertyValue::Setter,
                        },
                    },
                })
                .collect(),
        ),
        other if bindings.expression(other).is_imported() => CallArgument::Imported,
        _ => CallArgument::Other,
    }
}

fn entry_of<'a>(bindings: &mut Bindings<'_, 'a>, property: &'a ObjectProperty<'a>) -> ObjectEntry {
    // Only the non-computed, written-out spelling sets the prototype.
    let sets_prototype = !property.shorthand
        && matches!(
            &property.key,
            PropertyKey::StaticIdentifier(_) | PropertyKey::StaticStringLiteral(_)
        );
    let key = key_of(bindings, &property.key);
    if sets_prototype && key.as_deref() == Some("__proto__") {
        return ObjectEntry::Prototype;
    }
    ObjectEntry::Property {
        key,
        value: bindings.value(&property.value),
    }
}

/// The property name, or `None` for a computed key this file does not prove.
fn key_of<'a>(bindings: &mut Bindings<'_, 'a>, key: &'a PropertyKey<'a>) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(identifier) => Some(identifier.name.to_string()),
        PropertyKey::StaticStringLiteral(literal) => Some(literal.value.display().to_string()),
        PropertyKey::StaticNumericLiteral(number) => Some(number.value.to_string()),
        key => match key.as_expression() {
            Some(Expression::NumericLiteral(number)) => Some(number.value.to_string()),
            Some(expression) => bindings.string(expression),
            None => None,
        },
    }
}
