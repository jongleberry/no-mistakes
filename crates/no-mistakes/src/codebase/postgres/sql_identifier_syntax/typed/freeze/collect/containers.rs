use super::{property_key, span, unwrap_ts_wrappers, Expression, Field, GetSpan, Node, Tracker};
use oxc_ast::ast::{
    ArrayExpression, ArrayExpressionElement, ObjectExpression, ObjectMethodKind, ObjectPropertyKind,
};
pub(super) fn object(object: &ObjectExpression<'_>) -> Node {
    Node::Object(
        object
            .properties
            .iter()
            .map(|property| match property {
                ObjectPropertyKind::ObjectProperty(property) => (
                    property_key(&property.key).map_or(Field::Unknown, |key| {
                        if key == "__proto__" && !property.key.is_computed() {
                            Field::Unknown
                        } else {
                            Field::Key(key.to_string())
                        }
                    }),
                    span(property.value.span()),
                ),
                ObjectPropertyKind::MethodProperty(property) => (
                    property_key(&property.key).map_or(Field::Unknown, |key| {
                        if key == "__proto__" && !property.key.is_computed() {
                            Field::Unknown
                        } else {
                            Field::Key(key.to_string())
                        }
                    }),
                    span(property.value.span()),
                ),
                ObjectPropertyKind::SpreadProperty(spread) => {
                    (Field::Spread, span(spread.argument.span()))
                }
            })
            .collect(),
    )
}
pub(super) fn array(array: &ArrayExpression<'_>) -> Node {
    let unknown = array
        .elements
        .iter()
        .any(|value| matches!(value, ArrayExpressionElement::SpreadElement(_)));
    Node::Object(
        array
            .elements
            .iter()
            .enumerate()
            .filter_map(|(index, value)| {
                if let ArrayExpressionElement::SpreadElement(value) = value {
                    Some((Field::Unknown, span(value.argument.span())))
                } else {
                    value.as_expression().map(|value| {
                        (
                            if unknown {
                                Field::Unknown
                            } else {
                                Field::Key(index.to_string())
                            },
                            span(value.span()),
                        )
                    })
                }
            })
            .collect(),
    )
}

pub(super) fn methods(tracker: &mut Tracker, object: &ObjectExpression<'_>) {
    let mut entries = Vec::new();
    for property in &object.properties {
        let (key, replacement) = match property {
            ObjectPropertyKind::ObjectProperty(property) => {
                let Some(key) = property_key(&property.key) else {
                    return;
                };
                let replacement = if let Expression::FunctionExpression(function) =
                    unwrap_ts_wrappers(&property.value)
                {
                    Some(span(function.span))
                } else {
                    None
                };
                (key, replacement)
            }
            ObjectPropertyKind::MethodProperty(property) => {
                let Some(key) = property_key(&property.key) else {
                    return;
                };
                let replacement =
                    (property.kind == ObjectMethodKind::Method).then(|| span(property.value.span));
                (key, replacement)
            }
            ObjectPropertyKind::SpreadProperty(_) => return,
        };
        entries.push(((span(object.span), key), replacement));
    }
    for (key, replacement) in entries {
        tracker.methods.remove(&key);
        if let Some(replacement) = replacement {
            tracker.methods.insert(key, replacement);
        }
    }
}

#[cfg(test)]
#[path = "containers_tests.rs"]
mod tests;
