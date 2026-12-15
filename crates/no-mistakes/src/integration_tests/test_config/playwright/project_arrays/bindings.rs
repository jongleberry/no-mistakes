use super::{shared, unwrap_ts_wrappers, Expression, Program};
use std::path::Path;

pub(super) fn stable_bindings<'a>(
    program: &'a Program<'a>,
    path: &Path,
    filter_objects: bool,
) -> std::collections::BTreeMap<String, &'a Expression<'a>> {
    let mut bindings = shared::top_level_object_bindings(program);
    // Preserve project identities for deadline analysis even when their fields
    // are mutable. String aliases must never supply stale directory literals.
    if bindings.is_empty() {
        return bindings;
    }
    // A helper body alone cannot resolve default, rest or destructured parameters.
    bindings.retain(|_, value| match unwrap_ts_wrappers(value) {
        Expression::ArrowFunctionExpression(f) => {
            f.params.items.is_empty() && f.params.rest.is_none()
        }
        Expression::FunctionExpression(f) => f.params.items.is_empty() && f.params.rest.is_none(),
        _ => true,
    });
    let original = bindings.clone();
    let sources = crate::integration_tests::runner_config::cached_sources();
    crate::playwright::playwright_config::filter_runner_bindings(
        program,
        &mut bindings,
        path,
        sources
            .as_deref()
            .map(|s| s as &dyn no_mistakes_ts_analysis::source_access::SourceAccess),
        |name, reassigned| {
            // Calls receive strings by value. Only a write to the binding itself
            // can change which directory the identifier denotes.
            let Some(value) = original.get(name) else {
                return true;
            };
            match unwrap_ts_wrappers(shared::expression_value(value, &original)) {
                Expression::StringLiteral(_) | Expression::TemplateLiteral(_) => reassigned,
                // Only retain identity and timeout metadata. No spread, method
                // or computed key can contribute a stale directory here.
                Expression::ObjectExpression(object) if !filter_objects => !object.properties.iter().all(|property| {
                    matches!(property, oxc_ast::ast::ObjectPropertyKind::ObjectProperty(p)
                        if !p.key.is_computed() && matches!(crate::ast::property_key_name(&p.key).as_deref(), Some("name" | "timeout")))
                }),
                _ => true,
            }
        },
    );
    bindings
}
