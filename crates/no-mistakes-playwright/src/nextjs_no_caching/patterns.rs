use super::const_values::{static_value, ConstScopes, StaticValue};
use oxc_ast::ast::{BindingPattern, Expression};

pub(super) fn banned_next_cache_import(name: &str) -> bool {
    matches!(
        name,
        "cacheLife"
            | "cacheTag"
            | "revalidatePath"
            | "revalidateTag"
            | "updateTag"
            | "unstable_cache"
    )
}

pub(super) fn banned_segment_config(
    name: &str,
    value: &Expression<'_>,
    scopes: &ConstScopes,
) -> bool {
    match name {
        "revalidate" => banned_revalidate_value(value, scopes),
        "fetchCache" => matches!(
            resolved_string(value, scopes).as_deref(),
            Some("force-cache" | "only-cache" | "default-cache")
        ),
        "dynamic" => matches!(
            resolved_string(value, scopes).as_deref(),
            Some("force-static" | "error")
        ),
        _ => false,
    }
}

fn banned_revalidate_value(value: &Expression<'_>, scopes: &ConstScopes) -> bool {
    match static_value(value, scopes) {
        Some(StaticValue::Bool(enabled)) => !enabled,
        Some(StaticValue::Number(number)) => number > 0.0,
        _ => false,
    }
}

fn resolved_string(value: &Expression<'_>, scopes: &ConstScopes) -> Option<String> {
    match static_value(value, scopes)? {
        StaticValue::String(text) => Some(text),
        _ => None,
    }
}

pub(super) fn single_binding_name(pattern: &BindingPattern<'_>) -> Option<String> {
    match pattern {
        BindingPattern::BindingIdentifier(id) => Some(id.name.to_string()),
        _ => None,
    }
}
