use super::{shared, unwrap_ts_wrappers, Expression, Program};

pub(super) fn stable_bindings<'a>(
    program: &'a Program<'a>,
    filter_objects: bool,
) -> std::collections::BTreeMap<String, &'a Expression<'a>> {
    let mut bindings = shared::top_level_object_bindings(program);
    // Preserve project identities for deadline analysis even when their fields
    // are mutable. String aliases must never supply stale directory literals.
    if bindings.is_empty() {
        return bindings;
    }
    let original = (!filter_objects).then(|| bindings.clone());
    crate::playwright::playwright_config::exclude_written(program, &mut bindings);
    if let Some(original) = original {
        for (name, value) in &original {
            if !matches!(
                unwrap_ts_wrappers(shared::expression_value(value, &original)),
                Expression::StringLiteral(_) | Expression::TemplateLiteral(_)
            ) {
                bindings.insert(name.clone(), *value);
            }
        }
    }
    bindings
}
