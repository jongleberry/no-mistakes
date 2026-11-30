use super::*;

impl ImportCollector {
    pub(super) fn callback_aggregate_alternative(
        &self,
        expression: &Expression<'_>,
        ordinary: &ValueExpression,
    ) -> Option<ValueExpression> {
        match expressions::unwrap_value_wrappers(expression) {
            Expression::ObjectExpression(object) => {
                if let ValueExpression::Object(fields, null_prototype) = ordinary {
                    self.callback_object_alternative(object, fields, *null_prototype)
                } else {
                    self.callback_aggregate_members(object.properties.iter().map(|property| {
                        match property {
                            ObjectPropertyKind::ObjectProperty(property) => &property.value,
                            ObjectPropertyKind::SpreadProperty(spread) => &spread.argument,
                        }
                    }))
                }
            }
            Expression::ArrayExpression(array)
                if !matches!(ordinary, ValueExpression::Array(_)) =>
            {
                self.callback_aggregate_members(array.elements.iter().filter_map(|element| {
                    match element {
                        oxc_ast::ast::ArrayExpressionElement::SpreadElement(spread) => {
                            Some(&spread.argument)
                        }
                        element => element.as_expression(),
                    }
                }))
            }
            _ => None,
        }
    }

    fn callback_aggregate_members<'a>(
        &self,
        expressions: impl Iterator<Item = &'a Expression<'a>>,
    ) -> Option<ValueExpression> {
        let fields: FxHashMap<_, _> = expressions
            .enumerate()
            .filter_map(|(slot, expression)| {
                let value = self.callback_escape_value(expression);
                (!matches!(value, ValueExpression::Unknown)).then(|| (slot.to_string(), value))
            })
            .collect();
        (!fields.is_empty()).then(|| ValueExpression::Array(std::sync::Arc::new(fields)))
    }

    fn callback_object_alternative(
        &self,
        object: &ObjectExpression<'_>,
        fields: &FxHashMap<String, ValueExpression>,
        null_prototype: bool,
    ) -> Option<ValueExpression> {
        let mut alternatives = fx_map();
        for property in &object.properties {
            let ObjectPropertyKind::ObjectProperty(property) = property else {
                return None;
            };
            let key = write_targets::property_key(&property.key)?;
            let Some(ordinary_field) = fields.get(&key) else {
                continue;
            };
            let value = self
                .callback_alternative(&property.value)
                .or_else(|| self.callback_aggregate_alternative(&property.value, ordinary_field));
            if let Some(value) = value {
                alternatives.insert(key, value);
            } else {
                alternatives.remove(&key);
            }
        }
        if alternatives.is_empty() {
            return None;
        }
        let mut fields = fields.clone();
        fields.extend(alternatives);
        Some(ValueExpression::Object(
            std::sync::Arc::new(fields),
            null_prototype,
        ))
    }
}
