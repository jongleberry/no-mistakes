use super::{is_reassigned_local, resolve_arg, ArgOutcome, ResolveContext, ValueExpression};

pub(super) fn resolve_binding(
    ctx: &ResolveContext<'_>,
    name: &str,
    scope: Option<usize>,
    out: &mut ArgOutcome,
) -> bool {
    let Some(scope) = scope.filter(|_| ctx.depth < 4) else {
        return false;
    };
    let flow = &ctx.ts.value_flow;
    let Some(alternative @ ValueExpression::Either(..)) = flow
        .callbacks
        .bindings
        .get(&scope)
        .and_then(|bindings| bindings.get(name))
    else {
        return false;
    };
    let Some(binding) = flow
        .bindings
        .iter()
        .find(|binding| binding.scope == scope && binding.name == name && binding.immutable)
    else {
        return false;
    };
    if !matches!(binding.value, ValueExpression::Derived(_))
        || is_reassigned_local(ctx.ts, name, scope)
    {
        return false;
    }
    let next = ResolveContext {
        depth: ctx.depth + 1,
        ..*ctx
    };
    resolve_arms(&next, &binding.value, alternative, out);
    true
}

fn resolve_arms(
    ctx: &ResolveContext<'_>,
    ordinary: &ValueExpression,
    alternative: &ValueExpression,
    out: &mut ArgOutcome,
) {
    if let (ValueExpression::Derived(parts), ValueExpression::Either(left, right)) =
        (ordinary, alternative)
    {
        if let [first, second] = parts.as_ref() {
            // The escape facts identify conditional arms. Ordinary leaf values
            // preserve the selected expression, including computed member reads.
            resolve_arms(ctx, first, left, out);
            resolve_arms(ctx, second, right, out);
            return;
        }
    }
    resolve_arg(ctx, ordinary, out);
}
