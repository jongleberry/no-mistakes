fn cursor_argument_reads(expression: &Expression<'_>, cursor: &str) -> bool {
    match expression {
        Expression::Identifier(id) => id.name == cursor,
        Expression::ObjectExpression(object) => {
            cursor_object_keys(expression, &mut FxHashSet::default())
                && object.properties.iter().any(|property| match property {
                    ObjectPropertyKind::ObjectProperty(property) => {
                        cursor_argument_reads(&property.value, cursor)
                    }
                    ObjectPropertyKind::MethodProperty(_) => false,
                    ObjectPropertyKind::SpreadProperty(spread) => {
                        cursor_argument_reads(&spread.argument, cursor)
                    }
                })
        }
        Expression::ConditionalExpression(conditional) => {
            let consequent = cursor_argument_reads(&conditional.consequent, cursor);
            let alternate = cursor_argument_reads(&conditional.alternate, cursor);
            match literal_truthiness(&conditional.test) {
                Some(true) => consequent,
                Some(false) => alternate,
                None => {
                    consequent
                        && (alternate
                            || matches!(&conditional.test,
                        Expression::Identifier(id) if id.name == cursor))
                }
            }
        }
        Expression::ParenthesizedExpression(parenthesized) => {
            cursor_argument_reads(&parenthesized.expression, cursor)
        }
        _ => false,
    }
}

fn cursor_object_keys(expression: &Expression<'_>, keys: &mut FxHashSet<String>) -> bool {
    match expression {
        Expression::ParenthesizedExpression(parenthesized) => {
            cursor_object_keys(&parenthesized.expression, keys)
        }
        Expression::ObjectExpression(object) => {
            object.properties.iter().all(|property| match property {
                ObjectPropertyKind::ObjectProperty(property) => {
                    !property.key.is_computed()
                        && property.key.static_name().is_some_and(|key| {
                            key.as_str()
                                .is_some_and(|name| keys.insert(name.to_string()))
                        })
                }
                ObjectPropertyKind::MethodProperty(property) => {
                    !property.key.is_computed()
                        && property.key.static_name().is_some_and(|key| {
                            key.as_str()
                                .is_some_and(|name| keys.insert(name.to_string()))
                        })
                }
                ObjectPropertyKind::SpreadProperty(spread) => {
                    cursor_object_keys(&spread.argument, keys)
                }
            })
        }
        Expression::ConditionalExpression(conditional) => {
            cursor_object_keys(&conditional.consequent, keys)
                && cursor_object_keys(&conditional.alternate, keys)
        }
        _ => false,
    }
}
