use super::{shared, unwrap_ts_wrappers, BTreeMap, BTreeSet, Expression, ObjectPropertyKind};

pub(super) fn extract_display_name(
    value: &Expression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
) -> Option<String> {
    if let Some(name) = shared::optional_string(value, source) {
        return Some(name);
    }
    let mut seen = BTreeSet::new();
    let object = shared::expression_config_object(value, bindings, &mut seen)?;
    object.properties.iter().find_map(|property| {
        let ObjectPropertyKind::ObjectProperty(prop) = property else {
            return None;
        };
        (shared::property_key_name(&prop.key).as_deref() == Some("name")).then(|| {
            let name_expr = shared::expression_value(&prop.value, bindings);
            shared::optional_string(unwrap_ts_wrappers(name_expr), source)
        })?
    })
}
