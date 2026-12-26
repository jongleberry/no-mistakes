use super::{
    FetchEvaluation, FetchObjectSummary, FieldState, NextObjectSummary, NextValue, SettingValue,
    FORCE_CACHE_MESSAGE, REVALIDATE_MESSAGE, TAGS_MESSAGE,
};
use crate::nextjs_no_caching::const_values::{
    is_null_or_undefined, lookup, property_name, static_value, ConstMap, StaticValue,
};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind, PropertyKey};

pub(in crate::nextjs_no_caching) fn summarize_object(
    object: &ObjectExpression<'_>,
    scopes: &[ConstMap],
) -> FetchObjectSummary {
    let mut summary = FetchObjectSummary::default();
    for entry in &object.properties {
        match entry {
            ObjectPropertyKind::SpreadProperty(spread) => {
                let arg = unwrap_ts_wrappers(&spread.argument);
                if is_null_or_undefined(arg, scopes) {
                    continue;
                }
                if let Some(spread_summary) = resolve_object_expr(arg, scopes) {
                    summary.merge(spread_summary);
                } else {
                    summary.apply_unknown_spread();
                }
            }
            ObjectPropertyKind::MethodProperty(method) => {
                set_property(&mut summary, &method.key, None, scopes);
            }
            ObjectPropertyKind::ObjectProperty(prop) => {
                set_property(&mut summary, &prop.key, Some(&prop.value), scopes);
            }
        }
    }
    summary
}

fn set_property(
    summary: &mut FetchObjectSummary,
    key: &PropertyKey<'_>,
    value: Option<&Expression<'_>>,
    scopes: &[ConstMap],
) {
    let Some(name) = property_name(key) else {
        summary.has_computed_key = true;
        return;
    };
    match name.as_str() {
        "cache" => summary
            .cache
            .set(value.map_or(SettingValue::Dynamic, |v| cache(v, scopes))),
        "next" => summary
            .next
            .set(value.map_or(NextValue::Dynamic, |v| next_value(v, scopes))),
        "revalidate" => summary
            .revalidate
            .set(value.map_or(SettingValue::Dynamic, |v| revalidate(v, scopes))),
        "tags" => summary
            .tags
            .set(value.map_or(SettingValue::Dynamic, |v| tags(v, scopes))),
        _ => {}
    }
}

pub(in crate::nextjs_no_caching) fn evaluate_summary(
    summary: FetchObjectSummary,
) -> FetchEvaluation {
    let mut eval = FetchEvaluation {
        findings: Vec::new(),
        max_unanalyzable: false,
        low_unanalyzable: summary.has_unknown_spread || summary.has_computed_key,
    };
    record_setting(&mut eval, summary.cache, FORCE_CACHE_MESSAGE);
    match summary.next {
        FieldState::Set(NextValue::Object(next)) => {
            eval.low_unanalyzable |= next.has_unknown_spread || next.has_computed_key;
            record_setting(&mut eval, next.revalidate, REVALIDATE_MESSAGE);
            record_setting(&mut eval, next.tags, TAGS_MESSAGE);
        }
        FieldState::Set(NextValue::Dynamic) => eval.low_unanalyzable = true,
        FieldState::Uncertain => {
            eval.max_unanalyzable = true;
            eval.low_unanalyzable = true;
        }
        FieldState::Set(NextValue::Safe) | FieldState::Unset | FieldState::PassUnknown => {}
    }
    eval
}

fn record_setting(
    eval: &mut FetchEvaluation,
    state: FieldState<SettingValue>,
    message: &'static str,
) {
    match state {
        FieldState::Set(SettingValue::Banned) => eval.findings.push(message),
        FieldState::Set(SettingValue::Dynamic) => eval.low_unanalyzable = true,
        FieldState::Uncertain => {
            eval.max_unanalyzable = true;
            eval.low_unanalyzable = true;
        }
        FieldState::Set(SettingValue::Safe) | FieldState::Unset | FieldState::PassUnknown => {}
    }
}

pub(super) fn resolve_object_expr(
    expr: &Expression<'_>,
    scopes: &[ConstMap],
) -> Option<FetchObjectSummary> {
    match unwrap_ts_wrappers(expr) {
        Expression::ObjectExpression(obj) => Some(summarize_object(obj, scopes)),
        Expression::Identifier(id) => match lookup(scopes, id.name.as_str()) {
            Some(StaticValue::Object(summary)) => Some(*summary),
            _ => None,
        },
        _ => None,
    }
}

fn cache(expr: &Expression<'_>, scopes: &[ConstMap]) -> SettingValue {
    match static_value(expr, scopes) {
        Some(StaticValue::String(value)) if value == "force-cache" => SettingValue::Banned,
        Some(
            StaticValue::String(_)
            | StaticValue::Bool(_)
            | StaticValue::Number(_)
            | StaticValue::NullOrUndefined,
        ) => SettingValue::Safe,
        _ => SettingValue::Dynamic,
    }
}

fn revalidate(expr: &Expression<'_>, scopes: &[ConstMap]) -> SettingValue {
    match static_value(expr, scopes) {
        Some(StaticValue::Bool(enabled)) if !enabled => SettingValue::Banned,
        Some(StaticValue::Number(value)) if value > 0.0 => SettingValue::Banned,
        Some(
            StaticValue::Bool(_)
            | StaticValue::Number(_)
            | StaticValue::String(_)
            | StaticValue::NullOrUndefined,
        ) => SettingValue::Safe,
        _ => SettingValue::Dynamic,
    }
}

fn tags(expr: &Expression<'_>, scopes: &[ConstMap]) -> SettingValue {
    match static_value(expr, scopes) {
        Some(StaticValue::Array) => SettingValue::Banned,
        Some(StaticValue::NullOrUndefined) => SettingValue::Safe,
        _ => SettingValue::Dynamic,
    }
}

fn next_value(expr: &Expression<'_>, scopes: &[ConstMap]) -> NextValue {
    if let Some(obj) = resolve_object_expr(expr, scopes) {
        return NextValue::Object(NextObjectSummary {
            revalidate: obj.revalidate,
            tags: obj.tags,
            has_unknown_spread: obj.has_unknown_spread,
            has_computed_key: obj.has_computed_key,
        });
    }
    if is_null_or_undefined(expr, scopes) {
        return NextValue::Safe;
    }
    NextValue::Dynamic
}
