use super::resolve::ResolveContext;
use super::resolve_import::{check_imported, find_import_binding, ImportOutcome};
use super::resolve_member::{has_receiver_mutation, resolve_exported_object_member};
use super::value_proof::CallbackValue;
use super::{exact_local_callable, ArgOutcome};
use crate::codebase::dependencies::extract::{ImportedBindingKind, ValueExpression};

pub(super) fn resolve_member(
    ctx: &ResolveContext<'_>,
    base: &ValueExpression,
    member: &str,
    out: &mut ArgOutcome,
) -> CallbackValue {
    let Some((name, scope, members)) = collect_member_chain(base, member) else {
        out.unresolved |= ctx.await_result || rooted_in_call(base);
        return CallbackValue::UNKNOWN;
    };
    if !matches!(scope, None | Some(0))
        || scope.is_some_and(|s| exact_local_callable(ctx.ts, name, s).is_some())
        || has_receiver_mutation(ctx.ts, name, scope)
    {
        out.unresolved |= ctx.await_result;
        return CallbackValue::UNKNOWN;
    }
    let Some(binding) = find_import_binding(ctx.ts, name) else {
        out.unresolved |= ctx.await_result;
        return CallbackValue::UNKNOWN;
    };
    // Await can replace an imported callable. Use the property's value facts
    // to filter each alternative before collecting its effect evidence.
    let outcome = if ctx.await_result || members.iter().any(|part| part.contains('.')) {
        ImportOutcome::Unresolved
    } else {
        let tail = members.join(".");
        let export_path = match binding.kind {
            ImportedBindingKind::Namespace => tail.clone(),
            ImportedBindingKind::Named => format!("{}.{tail}", binding.imported),
            ImportedBindingKind::Default => format!("default.{tail}"),
        };
        check_imported(
            ctx,
            &format!("{name}.{tail}"),
            &binding.specifier,
            &export_path,
            out,
        )
    };
    let member = (ctx.depth < 4)
        .then(|| resolve_exported_object_member(ctx, binding, &members, out))
        .flatten();
    if matches!(outcome, ImportOutcome::Unresolved) && member.is_none() {
        out.unresolved = true;
    }
    if matches!(outcome, ImportOutcome::Callable) {
        CallbackValue::OBJECT
    } else {
        member.unwrap_or(CallbackValue::UNKNOWN)
    }
}

fn rooted_in_call(mut base: &ValueExpression) -> bool {
    while let ValueExpression::Member(inner, _) | ValueExpression::Awaited(inner) = base {
        base = inner;
    }
    matches!(base, ValueExpression::Call(..))
}

fn collect_member_chain<'a>(
    mut expr: &'a ValueExpression,
    tail: &'a str,
) -> Option<(&'a str, Option<usize>, Vec<&'a str>)> {
    let mut parts = vec![tail];
    while let ValueExpression::Member(base, member) = expr {
        parts.push(member.as_str());
        expr = base.as_ref();
    }
    let ValueExpression::Named { name, scope, .. } = expr else {
        return None;
    };
    parts.reverse();
    Some((name.as_str(), *scope, parts))
}
