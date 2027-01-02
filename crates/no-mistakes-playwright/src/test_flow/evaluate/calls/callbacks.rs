use crate::test_flow::evaluate::Runtime;
use crate::test_flow::CallbackKind;

pub(in crate::test_flow::evaluate) fn callback_kind(value: &Runtime<'_>) -> CallbackKind {
    match value {
        Runtime::Callback(kind) => kind.without_event(),
        Runtime::Closure(closure) => closure.kind.without_event(),
        Runtime::PendingCallback | Runtime::PendingAssertion => CallbackKind::PendingOp,
        Runtime::Options { callback, .. } => *callback,
        Runtime::Sequence(items) => items
            .iter()
            .map(callback_kind)
            .max()
            .unwrap_or(CallbackKind::Safe),
        Runtime::Record(record) => record.max_callback_kind(callback_kind),
        _ => CallbackKind::Safe,
    }
}

pub(in crate::test_flow::evaluate) fn has_awaited_callback(value: &Runtime<'_>) -> bool {
    match value {
        Runtime::Callback(kind) | Runtime::Options { callback: kind, .. } => {
            *kind != CallbackKind::Safe
        }
        Runtime::Sequence(items) => items.iter().any(has_awaited_callback),
        Runtime::Record(record) => record.any(has_awaited_callback),
        _ => false,
    }
}

pub(in crate::test_flow::evaluate) fn has_callback_effect(value: &Runtime<'_>) -> bool {
    match value {
        Runtime::Closure(closure) => closure.kind != CallbackKind::Safe,
        Runtime::Sequence(items) => items.iter().any(has_callback_effect),
        Runtime::Record(record) => record.any(has_callback_effect),
        _ => has_awaited_callback(value),
    }
}

pub(in crate::test_flow::evaluate) fn has_unproven_closure(value: &Runtime<'_>) -> bool {
    match value {
        Runtime::Closure(closure) => closure.unproven,
        Runtime::Sequence(items) => items.iter().any(has_unproven_closure),
        Runtime::Record(record) => record.any(has_unproven_closure),
        _ => false,
    }
}

fn closure_or_nested_effect(value: &Runtime<'_>) -> bool {
    matches!(value, Runtime::Closure(closure) if closure.kind != CallbackKind::Safe)
        || has_nested_callback_effect(value)
}

pub(in crate::test_flow::evaluate) fn has_nested_callback_effect(value: &Runtime<'_>) -> bool {
    match value {
        Runtime::Sequence(items) => items.iter().any(closure_or_nested_effect),
        Runtime::Record(record) => record.any(closure_or_nested_effect),
        _ => false,
    }
}

pub(in crate::test_flow::evaluate) fn is_pending_or_awaited_callback(value: &Runtime<'_>) -> bool {
    callback_kind(value) != CallbackKind::Safe
}

pub(in crate::test_flow::evaluate) fn is_pending_call(
    target: &Runtime<'_>,
    args: &[Runtime<'_>],
) -> bool {
    callback_kind(target) >= CallbackKind::PendingOp
        || args
            .iter()
            .any(|arg| callback_kind(arg) >= CallbackKind::PendingOp)
}

pub(in crate::test_flow::evaluate) fn is_immediate_call(
    target: &Runtime<'_>,
    args: &[Runtime<'_>],
) -> bool {
    callback_kind(target) >= CallbackKind::PendingOp
        || args
            .iter()
            .any(|arg| callback_kind(arg) == CallbackKind::ImmediateOp)
}

pub(super) fn is_awaited_callback_call(target: &Runtime<'_>, args: &[Runtime<'_>]) -> bool {
    is_pending_or_awaited_callback(target) || args.iter().any(is_pending_or_awaited_callback)
}

pub(super) fn bind_callback_kind(kind: CallbackKind, args: &[Runtime<'_>]) -> CallbackKind {
    args.iter().map(callback_kind).fold(kind, Ord::max)
}

pub(super) fn fallback_result<'a>(
    target: &Runtime<'a>,
    args: &[Runtime<'a>],
    (awaited, line): (bool, Option<u32>),
    helper: &Option<std::sync::Arc<str>>,
    effects: &mut crate::test_flow::evaluate::Effects,
) -> Result<Runtime<'a>, &'static str> {
    if (awaited && is_awaited_callback_call(target, args)) || is_immediate_call(target, args) {
        return Err(crate::test_flow::evaluate::handles::INLINE_CALLBACK);
    }
    if awaited && super::values::any_opaque(args) {
        effects.note_opaque_call(line, helper.as_ref());
        return Ok(Runtime::OpaqueFixture);
    }
    Ok(if !awaited && is_pending_call(target, args) {
        Runtime::PendingCallback
    } else {
        Runtime::Other
    })
}

pub(super) fn page_listener_callback(
    receiver: &Runtime<'_>,
    method: &str,
    args: &[Runtime<'_>],
) -> bool {
    use crate::test_flow::evaluate::handles::is_page_listener;
    use crate::test_flow::evaluate::helpers::HelperValue;
    let event = match args.first() {
        Some(Runtime::Text(text)) => Some(text.as_ref()),
        _ => None,
    };
    matches!(
        args.get(1),
        Some(Runtime::Callback(_) | Runtime::Closure(_))
    ) && is_page_listener(receiver.handle(), method, event)
}
