use super::*;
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
    if object.properties.iter().any(|property| !match property {
        ObjectPropertyKind::ObjectProperty(property) => property_key(&property.key).is_some(),
        ObjectPropertyKind::MethodProperty(property) => property_key(&property.key).is_some(),
        ObjectPropertyKind::SpreadProperty(_) => false,
    }) {
        return;
    }
    for property in &object.properties {
        match property {
            ObjectPropertyKind::ObjectProperty(property) => {
                let key = (span(object.span), property_key(&property.key).unwrap());
                tracker.methods.remove(&key);
                if let Expression::FunctionExpression(function) =
                    unwrap_ts_wrappers(&property.value)
                {
                    tracker.methods.insert(key, span(function.span));
                }
            }
            ObjectPropertyKind::MethodProperty(property) => {
                let key = (span(object.span), property_key(&property.key).unwrap());
                tracker.methods.remove(&key);
                if property.kind == ObjectMethodKind::Method {
                    tracker.methods.insert(key, span(property.value.span));
                }
            }
            ObjectPropertyKind::SpreadProperty(_) => {}
        }
    }
}
