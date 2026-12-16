use super::{
    expressions, fx_map, write_targets, CallableId, Expression, FxHashMap, ImportCollector,
    ObjectExpression, ObjectMethodKind, ObjectPropertyKind, ValueExpression,
};

#[derive(Default)]
struct ObjectAccumulator {
    fields: FxHashMap<String, ValueExpression>,
    shadowable: FxHashMap<String, ValueExpression>,
    spreads: Vec<ValueExpression>,
    dynamic: Vec<ValueExpression>,
    has_unknown: bool,
}

impl ObjectAccumulator {
    fn mark_open(&mut self) {
        self.has_unknown = true;
        for (key, value) in self.fields.drain() {
            self.shadowable.insert(key, value);
        }
    }

    fn mark_spread(&mut self, spread: ValueExpression) {
        self.mark_open();
        self.spreads.push(spread);
    }

    fn mark_dynamic(&mut self, value: ValueExpression) {
        self.mark_open();
        self.dynamic.push(value);
    }

    fn set_field(&mut self, key: String, value: ValueExpression) {
        self.shadowable.remove(&key);
        self.fields.insert(key, value);
    }

    fn finish(mut self, ordinary: &ValueExpression) -> Option<ValueExpression> {
        let null_prototype = matches!(ordinary, ValueExpression::Object(_, true));
        if !self.has_unknown {
            if let ValueExpression::Object(orig_fields, _) = ordinary {
                if orig_fields.as_ref() == &self.fields {
                    return None;
                }
            }
            return Some(ValueExpression::Object(
                std::sync::Arc::new(self.fields),
                null_prototype,
            ));
        }
        if !self.shadowable.is_empty() {
            self.spreads.push(ValueExpression::Object(
                std::sync::Arc::new(self.shadowable),
                false,
            ));
        }
        Some(ValueExpression::OpenObject(
            std::sync::Arc::new(self.fields),
            self.spreads.into(),
            self.dynamic.into(),
        ))
    }
}

impl ImportCollector {
    pub(super) fn callback_aggregate_alternative(
        &self,
        expression: &Expression<'_>,
        ordinary: &ValueExpression,
    ) -> Option<ValueExpression> {
        match expressions::unwrap_value_wrappers(expression) {
            Expression::ObjectExpression(object) => {
                let mut acc = ObjectAccumulator::default();
                self.collect_object_properties(object, &mut acc);
                acc.finish(ordinary)
            }
            Expression::ArrayExpression(array) => {
                if let ValueExpression::Array(fields) = ordinary {
                    self.callback_array_alternative(array, fields, super::Projection::Escape)
                } else {
                    self.callback_spread_array(array)
                }
            }
            Expression::SequenceExpression(sequence) => {
                self.callback_aggregate_alternative(sequence.expressions.last()?, ordinary)
            }
            _ => None,
        }
    }

    pub(super) fn callback_array_alternative(
        &self,
        array: &oxc_ast::ast::ArrayExpression<'_>,
        fields: &FxHashMap<String, ValueExpression>,
        projection: super::Projection,
    ) -> Option<ValueExpression> {
        let mut alternatives = fx_map();
        for (index, element) in array.elements.iter().enumerate() {
            let Some(expr) = element.as_expression() else {
                continue;
            };
            let key = index.to_string();
            let Some(ordinary_elem) = fields.get(&key) else {
                continue;
            };
            let value = self
                .callback_alternative_inner(expr, false, projection)
                .or_else(|| self.callback_aggregate_alternative(expr, ordinary_elem));
            if let Some(value) = value {
                alternatives.insert(key, value);
            }
        }
        if alternatives.is_empty() {
            return None;
        }
        let mut updated = fields.clone();
        updated.extend(alternatives);
        Some(ValueExpression::Array(std::sync::Arc::new(updated)))
    }

    fn callback_spread_array(
        &self,
        array: &oxc_ast::ast::ArrayExpression<'_>,
    ) -> Option<ValueExpression> {
        let mut combined: Option<ValueExpression> = None;
        for element in &array.elements {
            let expr = match element {
                oxc_ast::ast::ArrayExpressionElement::SpreadElement(spread) => &spread.argument,
                element => {
                    let Some(expr) = element.as_expression() else {
                        continue;
                    };
                    expr
                }
            };
            let value = self.callback_escape_value(expr);
            if matches!(value, ValueExpression::Unknown) {
                continue;
            }
            combined = Some(match combined {
                None => value,
                Some(prev) => {
                    ValueExpression::Either(std::sync::Arc::new(prev), std::sync::Arc::new(value))
                }
            });
        }
        combined.map(|value| {
            let mut fields = fx_map();
            fields.insert("*".to_string(), value);
            ValueExpression::Array(std::sync::Arc::new(fields))
        })
    }

    fn collect_object_properties(
        &self,
        object: &ObjectExpression<'_>,
        acc: &mut ObjectAccumulator,
    ) {
        for property in &object.properties {
            match property {
                ObjectPropertyKind::SpreadProperty(spread) => {
                    if let Expression::ObjectExpression(inner) =
                        expressions::unwrap_value_wrappers(&spread.argument)
                    {
                        self.collect_object_properties(inner, acc);
                    } else {
                        acc.mark_spread(self.callback_escape_value(&spread.argument));
                    }
                }
                ObjectPropertyKind::ObjectProperty(property) => {
                    let Some(key) = write_targets::property_key(&property.key) else {
                        acc.mark_dynamic(self.callback_escape_value(&property.value));
                        continue;
                    };
                    let value = self.callback_escape_value(&property.value);
                    acc.set_field(key, value);
                }
                ObjectPropertyKind::MethodProperty(property) => {
                    let callable = ValueExpression::Callable(CallableId(property.value.span.start));
                    if property.kind != ObjectMethodKind::Method {
                        acc.mark_dynamic(callable);
                        continue;
                    }
                    let Some(key) = write_targets::property_key(&property.key) else {
                        acc.mark_dynamic(callable);
                        continue;
                    };
                    acc.set_field(key, callable);
                }
            }
        }
    }
}
