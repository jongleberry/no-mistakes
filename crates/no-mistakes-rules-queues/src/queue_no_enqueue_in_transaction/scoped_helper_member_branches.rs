use super::{
    builtins, project_member, reexports, FileEnv, FxHashSet, MemberOutcome, TransactionRuleHost,
    ValueExpression, WriteCutoff,
};

pub(in super::super) fn unproven_member_callback<H: TransactionRuleHost>(
    env: &FileEnv<'_, H>,
    argument: &ValueExpression,
    cutoff: WriteCutoff,
    seen: &mut FxHashSet<*const ValueExpression>,
) -> bool {
    if !seen.insert(std::ptr::from_ref(argument)) {
        return false;
    }
    if let Some((first, second)) = branch_parts(argument) {
        return unproven_member_callback(env, first, cutoff, seen)
            || second.is_some_and(|s| unproven_member_callback(env, s, cutoff, seen));
    }
    match argument {
        ValueExpression::Member(receiver, member) => {
            reexports::resolve_imported_expr(env, argument).is_none()
                && matches!(
                    project_member(env, receiver, member, cutoff),
                    MemberOutcome::Unproven(_)
                )
        }
        ValueExpression::Named {
            name,
            scope: Some(scope),
            ..
        } if !env.invalidated_locals.contains(&(*scope, name.as_str()))
            && !builtins::is_builtin_global_fn(argument, &env.imports) =>
        {
            super::super::callback_binding(env, *scope, name)
                .is_some_and(|bound| unproven_member_callback(env, bound, cutoff, seen))
        }
        _ => false,
    }
}

pub(super) fn branch_parts(
    expr: &ValueExpression,
) -> Option<(&ValueExpression, Option<&ValueExpression>)> {
    match expr {
        ValueExpression::Either(l, r)
        | ValueExpression::ShortCircuit(_, l, r)
        | ValueExpression::Nullish(l, r)
        | ValueExpression::Default(l, r) => Some((l, Some(r))),
        ValueExpression::Awaited(inner) => Some((inner, None)),
        _ => None,
    }
}
