use super::{is_reassigned_local, resolve_arg, ArgOutcome, ResolveContext, ValueExpression};

pub(super) fn resolve_binding(
    ctx: &ResolveContext<'_>,
    name: &str,
    scope: Option<usize>,
    out: &mut ArgOutcome,
) -> Option<super::CallbackValue> {
    let scope = scope.filter(|_| ctx.depth < 4)?;
    let flow = &ctx.ts.value_flow;
    let Some(alternative @ ValueExpression::Either(..)) = flow
        .callbacks
        .bindings
        .get(&scope)
        .and_then(|bindings| bindings.get(name))
    else {
        return None;
    };
    let binding = flow
        .bindings
        .iter()
        .find(|binding| binding.scope == scope && binding.name == name && binding.immutable)?;
    if !matches!(binding.value, ValueExpression::Derived(_))
        || is_reassigned_local(ctx.ts, name, scope)
    {
        return None;
    }
    let next = ResolveContext {
        depth: ctx.depth + 1,
        ..*ctx
    };
    let selected = flow
        .callbacks
        .invocation_bindings
        .get(&scope)
        .and_then(|bindings| bindings.get(name))
        .unwrap_or(alternative);
    Some(resolve_arg(&next, selected, out))
}
