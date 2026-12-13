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
    let original = bindings.clone();
    crate::playwright::playwright_config::filter_runner_bindings(
        program,
        &mut bindings,
        |name, reassigned| {
            // Calls receive strings by value. Only a write to the binding itself
            // can change which directory the identifier denotes.
            if original.get(name).is_some_and(|value| {
                matches!(
                    unwrap_ts_wrappers(shared::expression_value(value, &original)),
                    Expression::StringLiteral(_) | Expression::TemplateLiteral(_)
                )
            }) {
                reassigned
            } else {
                filter_objects
            }
        },
    );
    bindings
}
