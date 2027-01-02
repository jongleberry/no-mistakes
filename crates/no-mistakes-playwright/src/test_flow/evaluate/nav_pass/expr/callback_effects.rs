use super::super::NavValue;
use super::refs::has_awaited_callback;
use crate::test_flow::CallbackKind;

pub(in super::super) fn has_callback_effect(value: &NavValue<'_>) -> bool {
    match value {
        NavValue::Closure(closure) => closure.kind != CallbackKind::Safe,
        NavValue::Sequence(items) => items.iter().any(has_callback_effect),
        NavValue::Record(record) => record.any(has_callback_effect),
        _ => has_awaited_callback(value),
    }
}

pub(in super::super) fn has_unproven_closure(value: &NavValue<'_>) -> bool {
    match value {
        NavValue::Closure(closure) => closure.unproven,
        NavValue::Sequence(items) => items.iter().any(has_unproven_closure),
        NavValue::Record(record) => record.any(has_unproven_closure),
        _ => false,
    }
}

fn closure_or_nested_effect(value: &NavValue<'_>) -> bool {
    matches!(value, NavValue::Closure(closure) if closure.kind != CallbackKind::Safe)
        || has_nested_callback_effect(value)
}

pub(in super::super) fn has_nested_callback_effect(value: &NavValue<'_>) -> bool {
    match value {
        NavValue::Sequence(items) => items.iter().any(closure_or_nested_effect),
        NavValue::Record(record) => record.any(closure_or_nested_effect),
        _ => false,
    }
}
