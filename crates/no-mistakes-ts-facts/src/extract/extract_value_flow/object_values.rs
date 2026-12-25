use super::{
    fx_map, write_targets, Expression, ImportCollector, ObjectExpression, ObjectPropertyKind,
    ValueExpression,
};
#[cfg(feature = "test-instrumentation")]
thread_local! {
    static ROOT_RHS_ACTIVE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    pub(super) static ROOT_RHS_MAPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
impl ImportCollector {
    pub(super) fn root_value_expression(&self, expression: &Expression<'_>) -> ValueExpression {
        #[cfg(feature = "test-instrumentation")]
        let previous = ROOT_RHS_ACTIVE.with(|active| active.replace(true));
        let value = self.value_expression(expression);
        #[cfg(feature = "test-instrumentation")]
        ROOT_RHS_ACTIVE.with(|active| active.set(previous));
        value
    }
    pub(super) fn object_value(&self, object: &ObjectExpression<'_>) -> ValueExpression {
        #[cfg(feature = "test-instrumentation")]
        if ROOT_RHS_ACTIVE.with(std::cell::Cell::get) {
            ROOT_RHS_MAPS.with(|count| count.set(count.get() + 1));
        }
        if object
            .properties
            .iter()
            .any(|property| matches!(property, ObjectPropertyKind::SpreadProperty(_)))
        {
            return self.spread_object_value(object);
        }
        let mut fields = fx_map();
        let mut null_prototype = false;
        for property in &object.properties {
            let ObjectPropertyKind::ObjectProperty(property) = property else {
                return ValueExpression::Unknown;
            };
            if property.key.is_computed() {
                return ValueExpression::Unknown;
            }
            let Some(key) = write_targets::property_key(&property.key) else {
                return ValueExpression::Unknown;
            };
            if key == "__proto__" && !property.shorthand {
                if matches!(
                    crate::syntax_helpers::unwrap_ts_wrappers(&property.value),
                    Expression::NullLiteral(_)
                ) {
                    null_prototype = true;
                    continue;
                }
                return ValueExpression::Unknown;
            }
            let value = self.aggregate_member(&property.value);
            fields.insert(key, value);
        }
        ValueExpression::Object(std::sync::Arc::new(fields), null_prototype)
    }

    /// An object literal with spreads. A written property is one possible value
    /// of its key only together with the spreads after its last write; earlier
    /// spreads are overwritten before they can contribute that key.
    fn spread_object_value(&self, object: &ObjectExpression<'_>) -> ValueExpression {
        let mut spread_values = Vec::new();
        let mut object_properties = Vec::new();
        for (index, property) in object.properties.iter().enumerate() {
            match property {
                ObjectPropertyKind::SpreadProperty(spread) => {
                    spread_values.push((index, self.value_expression(&spread.argument)));
                }
                ObjectPropertyKind::ObjectProperty(property) => {
                    if property.key.is_computed() {
                        return ValueExpression::Unknown;
                    }
                    let Some(key) = write_targets::property_key(&property.key) else {
                        return ValueExpression::Unknown;
                    };
                    if key == "__proto__" {
                        return ValueExpression::Unknown;
                    }
                    object_properties.push((index, key, property));
                }
                ObjectPropertyKind::MethodProperty(_) => return ValueExpression::Unknown,
            }
        }
        let mut fields = fx_map();
        for (index, key, property) in object_properties {
            let mut value = self.aggregate_member(&property.value);
            for (_, spread) in spread_values
                .iter()
                .filter(|(spread_index, _)| *spread_index > index)
            {
                value = ValueExpression::Either(
                    std::sync::Arc::new(value),
                    std::sync::Arc::new(ValueExpression::Member(
                        std::sync::Arc::new(spread.clone()),
                        key.clone(),
                    )),
                );
            }
            fields.insert(key, value);
        }
        ValueExpression::OpenObject(
            std::sync::Arc::new(fields),
            spread_values
                .into_iter()
                .map(|(_, value)| value)
                .collect::<Vec<_>>()
                .into(),
            Vec::new().into(),
        )
    }

    // Object and array patterns both skip defaults for falsy scalars.
    pub(super) fn aggregate_member(&self, expression: &Expression<'_>) -> ValueExpression {
        match super::expressions::unwrap_value_wrappers(expression) {
            Expression::NumericLiteral(n) => ValueExpression::Scalar(n.value != 0.0),
            Expression::BooleanLiteral(b) => ValueExpression::Scalar(b.value),
            Expression::StringLiteral(s) => ValueExpression::Scalar(!s.value.is_empty()),
            Expression::BigIntLiteral(n) => {
                ValueExpression::Scalar(super::super::bigint_literal_is_nonzero(&n.value))
            }
            _ => self.value_expression(expression),
        }
    }
}
