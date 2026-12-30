use super::{shared, unwrap_ts_wrappers, Expression, ObjectPropertyKind};

pub(super) fn static_project_name(value: &Expression<'_>, source: &str) -> Option<String> {
    shared::optional_string(value, source).or_else(|| {
        let Expression::ObjectExpression(object) = unwrap_ts_wrappers(value) else {
            return None;
        };
        object
            .properties
            .iter()
            .find_map(|property| match property {
                ObjectPropertyKind::ObjectProperty(property)
                    if !property.key.is_computed()
                        && shared::property_key_name(&property.key).as_deref() == Some("label") =>
                {
                    shared::optional_string(&property.value, source)
                }
                _ => None,
            })
    })
}
