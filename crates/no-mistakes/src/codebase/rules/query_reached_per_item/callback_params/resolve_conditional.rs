use super::has_callable_mutation;
use super::{
    exact_local_callable, is_reassigned_local, resolve_arg, ArgOutcome, ResolveContext,
};

pub(super) fn resolve_binding(
    ctx: &ResolveContext<'_>,
    name: &str,
    scope: Option<usize>,
    out: &mut ArgOutcome,
) -> Option<super::CallbackValue> {
    let scope = scope.filter(|_| ctx.depth < 4)?;
    if exact_local_callable(ctx.ts, name, scope).is_some() {
        return None;
    }
    let flow = &ctx.ts.value_flow;
    let alternative = flow
        .callbacks
        .bindings
        .get(&scope)
        .and_then(|bindings| bindings.get(name))?;
    if !flow.bindings.iter().any(|binding| {
        binding.scope == scope
            && binding.name == name
            && binding.immutable
            && binding.invalidated_at.is_none()
    }) || is_reassigned_local(ctx.ts, name, scope)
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
    let mut value = resolve_arg(&next, selected, out);
    if has_callable_mutation(ctx.ts, name, scope) {
        value.thenable = true;
        value.preserved_callable = false;
        out.unresolved |= ctx.await_result;
    }
    Some(value)
}
