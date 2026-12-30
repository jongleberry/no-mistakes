use super::resolve::ResolveContext;
use super::resolve_import::{check_imported, configured_import_sink, ImportOutcome};
use super::resolve_member::resolve_exported_object_member;
use super::value_proof::CallbackValue;
use super::ArgOutcome;
use no_mistakes_core::codebase::dependencies::extract::{
    ImportedBinding, ImportedBindingKind, ValueExpression,
};

pub(super) fn resolve_member(
    ctx: &ResolveContext<'_>,
    base: &ValueExpression,
    member: &str,
    out: &mut ArgOutcome,
) -> CallbackValue {
    let (root, members) = split_member_chain(base, member);
    super::resolve_receiver::resolve_member_on_expr(ctx, root, &members, out)
}

pub(super) fn resolve_imported_member(
    ctx: &ResolveContext<'_>,
    binding: &ImportedBinding,
    name: &str,
    members: &[&str],
    out: &mut ArgOutcome,
) -> CallbackValue {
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
            .then(|| resolve_exported_object_member(ctx, binding, members, out))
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

fn split_member_chain<'a>(
    mut expr: &'a ValueExpression,
    tail: &'a str,
) -> (&'a ValueExpression, Vec<&'a str>) {
    let mut parts = vec![tail];
    while let ValueExpression::Member(base, member) = expr {
        parts.push(member.as_str());
        expr = base.as_ref();
    }
    parts.reverse();
    (expr, parts)
}
