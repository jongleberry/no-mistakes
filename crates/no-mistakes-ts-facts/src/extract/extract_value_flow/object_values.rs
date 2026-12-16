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
