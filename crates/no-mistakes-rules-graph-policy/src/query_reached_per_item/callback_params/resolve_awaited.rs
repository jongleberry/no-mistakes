use super::resolve::{resolve_arg, ResolveContext};
use super::value_proof::{is_plain_awaited_binding, CallbackValue};
use super::ArgOutcome;
use no_mistakes_core::codebase::dependencies::extract::ValueExpression;

// A reference can select a callback that await replaces. Filter its effect
// paths individually while returning the original value for branch selection.
pub(super) fn resolve_awaited_reference(
    ctx: &ResolveContext<'_>,
    arg: &ValueExpression,
    out: &mut ArgOutcome,
) -> CallbackValue {
    let mut operand = ArgOutcome::default();
    let original = ResolveContext {
        await_result: false,
        ..*ctx
    };
    let value = resolve_arg(&original, arg, &mut operand);
    let plain_local = matches!(arg, ValueExpression::Named { name, scope: Some(scope), .. }
        if is_plain_awaited_binding(ctx.ts, name, *scope));
    if !value.thenable || plain_local {
        out.merge(operand);
    } else {
        out.unresolved = true;
    }
    CallbackValue {
        thenable: value.thenable && !plain_local,
        preserved_callable: plain_local || (!value.thenable && value.preserved_callable),
        ..value
    }
}
