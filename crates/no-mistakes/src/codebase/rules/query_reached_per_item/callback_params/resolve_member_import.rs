use super::resolve::ResolveContext;
use super::resolve_import::{check_imported, configured_import_sink, find_import_binding, ImportOutcome};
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
    let selector = (!members.iter().any(|part| part.contains('.'))).then(|| {
        let tail = members.join(".");
        let export_path = match binding.kind {
            ImportedBindingKind::Namespace => tail.clone(),
            ImportedBindingKind::Named => format!("{}.{tail}", binding.imported),
            ImportedBindingKind::Default => format!("default.{tail}"),
        };
        (format!("{name}.{tail}"), export_path)
    });
    let resolve_value = |out: &mut ArgOutcome| {
        (ctx.depth < 4)
            .then(|| resolve_exported_object_member(ctx, binding, &members, out))
            .flatten()
    };
    if ctx.await_result {
        let value = resolve_value(out).unwrap_or(CallbackValue::UNKNOWN);
        out.unresolved |= value.thenable;
        if let Some((display, export)) = selector.filter(|_| value.preserved_callable) {
            if let Some(tx) = configured_import_sink(ctx, &display, &binding.specifier, &export) {
                out.merge_direct(&display, tx);
            }
        }
        return value;
    }
    let outcome = selector.map_or(ImportOutcome::Unresolved, |(display, export)| {
        check_imported(ctx, &display, &binding.specifier, &export, out)
    });
    let member = resolve_value(out);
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
