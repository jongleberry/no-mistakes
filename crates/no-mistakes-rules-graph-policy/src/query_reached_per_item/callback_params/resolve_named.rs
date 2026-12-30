use super::super::resolve_import::{check_imported, named_import, stable_named, ImportOutcome};
use super::super::value_proof::{has_callable_mutation, CallbackValue};
use super::super::{exact_local_callable, is_reassigned_local, local_callable_node, ArgOutcome};
use super::{conditional, resolve_arg, ResolveContext};

pub(super) fn resolve_named(
    ctx: &ResolveContext<'_>,
    name: &str,
    scope: Option<usize>,
    matched: bool,
    out: &mut ArgOutcome,
) -> CallbackValue {
    if let Some(value) = conditional::resolve_binding(ctx, name, scope, out) {
        return value;
    }
    if matched {
        return CallbackValue::from_known_callable(stable_named(ctx, name, scope));
    }
    if let Some(s) = scope {
        if is_reassigned_local(ctx.ts, name, s) {
            return CallbackValue::UNKNOWN;
        }
        if let Some(cb_id) = exact_local_callable(ctx.ts, name, s) {
            if let Some(node) = local_callable_node(ctx.ts, ctx.file, cb_id) {
                out.push_node(ctx.excluded, node);
            }
            return CallbackValue::OBJECT;
        }
        if ctx.depth < 4 {
            if let Some(b) = ctx.ts.value_flow.bindings.iter().find(|b| {
                b.scope == s && b.name == name && b.immutable && b.invalidated_at.is_none()
            }) {
                let next_ctx = ResolveContext {
                    depth: ctx.depth + 1,
                    ..*ctx
                };
                let mut value = resolve_arg(&next_ctx, &b.value, out);
                if has_callable_mutation(ctx.ts, name, s) {
                    value.thenable = true;
                    value.preserved_callable = false;
                    out.unresolved |= ctx.await_result;
                }
                return value;
            }
        }
    }
    let Some((specifier, export)) = named_import(ctx.ts, name, scope) else {
        return CallbackValue::UNKNOWN;
    };
    match check_imported(ctx, name, specifier, export, out) {
        ImportOutcome::Callable => CallbackValue::OBJECT,
        ImportOutcome::Declared => CallbackValue::UNKNOWN,
        ImportOutcome::Unresolved => {
            out.unresolved = true;
            CallbackValue::UNKNOWN
        }
    }
}
