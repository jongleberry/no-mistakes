use super::{expression, functions::function_expression, Expr};
use oxc_ast::ast::{ObjectExpression, ObjectMethodKind, ObjectPropertyKind};

pub(super) fn object(value: &ObjectExpression<'_>, source: &str) -> Expr {
    let precise = value.properties.iter().all(|property| {
        let key = match property {
            ObjectPropertyKind::ObjectProperty(property) => &property.key,
            ObjectPropertyKind::MethodProperty(property)
                if property.kind == ObjectMethodKind::Method =>
            {
                &property.key
            }
            ObjectPropertyKind::MethodProperty(_) | ObjectPropertyKind::SpreadProperty(_) => {
                return false;
            }
        };
        !key.is_computed()
            && no_mistakes_ts_facts::ast::property_key_name(key)
                .is_some_and(|name| name != "__proto__")
    });
    if precise {
        let (keys, values) = value
            .properties
            .iter()
            .filter_map(|property| match property {
                ObjectPropertyKind::ObjectProperty(property) => Some((
                    no_mistakes_ts_facts::ast::property_key_name(&property.key)?.into_owned(),
                    expression(&property.value, source),
                )),
                ObjectPropertyKind::MethodProperty(property) => Some((
                    no_mistakes_ts_facts::ast::property_key_name(&property.key)?.into_owned(),
                    function_expression(&property.value, source),
                )),
                ObjectPropertyKind::SpreadProperty(_) => None,
            })
            .unzip();
        return Expr::Record(values, keys);
    }
    Expr::Object(
        value
            .properties
            .iter()
            .map(|property| match property {
                ObjectPropertyKind::ObjectProperty(property) => {
                    let value = expression(&property.value, source);
                    if property.key.is_computed() {
                        // Computed keys run first, but do not become property values.
                        let key = property.key.as_expression().expect("computed property key");
                        Expr::Sequence(vec![
                            Expr::Discard(Box::new(expression(key, source))),
                            value,
                        ])
                    } else {
                        value
                    }
                }
                ObjectPropertyKind::MethodProperty(property) => {
                    let value = function_expression(&property.value, source);
                    if property.key.is_computed() {
                        let key = property.key.as_expression().expect("computed method key");
                        Expr::Sequence(vec![
                            Expr::Discard(Box::new(expression(key, source))),
                            value,
                        ])
                    } else {
                        value
                    }
                }
                ObjectPropertyKind::SpreadProperty(spread) => {
                    // Conservatively retain the spread object's property candidates.
                    Expr::Member(
                        Box::new(expression(&spread.argument, source)),
                        String::new(),
                    )
                }
            })
            .collect(),
    )
}
