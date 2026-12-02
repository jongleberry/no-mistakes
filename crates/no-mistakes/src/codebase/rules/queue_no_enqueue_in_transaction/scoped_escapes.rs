use super::analyze::CallKey;
use super::builtins::{self, BuiltinCall};
use super::callbacks::CallbackWalk;
use super::callbacks_deferred::CallbackContext;
use super::receivers::{classify_builtin_site, FileEnv};
use super::scoped::helpers;
use crate::codebase::dependencies::extract::{
    CallableId, InvocationKind, ValueCall, ValueExpression,
};
use crate::codebase::dependencies::graph::{ResolvedCallSite, ResolvedCallTarget};
use crate::fx::FxHashMap;
use std::ops::Range;

pub(super) const ARGUMENT: &str = "an argument can carry a configured publisher outside the proven transaction execution path; pass job data and publish after commit";
pub(super) type WriteCutoff = Option<(Option<CallableId>, u32)>;
pub(super) type HelperMemo = FxHashMap<(CallableId, WriteCutoff), bool>;

pub(super) struct EscapeChecks<'a, 'm> {
    pub(super) env: &'m FileEnv<'a>,
    pub(super) sites_by_caller: &'m FxHashMap<CallableId, Vec<&'a ResolvedCallSite>>,
    pub(super) calls_by_key: &'m FxHashMap<CallKey<'a>, Vec<&'a ValueCall>>,
}

impl EscapeChecks<'_, '_> {
    pub(super) fn arguments(
        &self,
        call: &ValueCall,
        builtin: Option<BuiltinCall>,
        cutoff: WriteCutoff,
        memo: &mut HelperMemo,
    ) -> bool {
        let mut pending = Vec::new();
        let followed = builtin.map_or(&[][..], |builtin| builtin.callbacks);
        helpers::argument_escapes(self.env, call, followed, cutoff, &mut pending)
            || self.pending_publishes(pending, cutoff, memo)
    }

    pub(super) fn storage(
        &self,
        owner: Option<CallableId>,
        range: Range<u32>,
        cutoff: WriteCutoff,
        walk: &mut CallbackWalk<'_>,
        memo: &mut HelperMemo,
        mut record_span: impl FnMut((u32, u32)),
    ) {
        let Some(escapes) = self.env.file_facts.value_flow.callbacks.escapes.get(&owner) else {
            return;
        };
        let start = escapes.partition_point(|escape| escape.offset < range.start);
        let end = escapes.partition_point(|escape| escape.offset < range.end);
        for escape in &escapes[start..end] {
            let mut pending = Vec::new();
            if escape.opaque
                || helpers::callback_publishes(self.env, &escape.value, cutoff, &mut pending)
                || self.pending_publishes(pending, cutoff, memo)
            {
                let target = String::from("unanalyzable");
                if walk.reported.insert((escape.offset, target.clone())) {
                    let item = super::finding_at(
                        self.env.ctx, self.env.file, escape.line, None,
                        "a stored or returned value can carry a configured publisher outside the transaction; pass job data and publish after commit",
                        target,
                    );
                    walk.diagnostics.unanalyzable(self.env.ctx.policy, item);
                    record_span((escape.start, escape.end));
                }
            }
        }
    }

    fn pending_publishes(
        &self,
        pending: Vec<CallableId>,
        cutoff: WriteCutoff,
        memo: &mut HelperMemo,
    ) -> bool {
        pending.into_iter().any(|owner| {
            *memo.entry((owner, cutoff)).or_insert_with(|| {
                helpers::reaches_publisher(
                    self.env,
                    owner,
                    cutoff,
                    self.sites_by_caller,
                    self.calls_by_key,
                )
            })
        })
    }
}

pub(super) fn is_global_object_method(env: &FileEnv<'_>, call: &ValueCall, target: &str) -> bool {
    let ValueExpression::Member(receiver, method) = &call.callee else {
        return false;
    };
    if call.bound || method != target {
        return false;
    }
    match receiver.as_ref() {
        ValueExpression::Named {
            name, scope: None, ..
        } => name == "Object" && !env.imports.contains_key("Object"),
        ValueExpression::Member(root, prop) if prop == "Object" => matches!(
            root.as_ref(),
            ValueExpression::Named { name, scope: None, .. }
                if matches!(name.as_str(), "globalThis" | "window" | "self" | "global")
                    && !env.imports.contains_key(name.as_str())
        ),
        _ => false,
    }
}

pub(super) fn push_written_member_values<'a>(
    env: &FileEnv<'a>,
    scope: usize,
    name: &str,
    member: Option<&str>,
    cutoff: WriteCutoff,
    out: &mut Vec<&'a ValueExpression>,
) {
    let writes = &env.file_facts.value_flow.callbacks.written_member_values;
    for write in writes.get(&(scope, name.to_string())).into_iter().flatten() {
        let after_cutoff = cutoff
            .is_some_and(|(tx_owner, tx_end)| write.owner == tx_owner && write.offset >= tx_end);
        if !after_cutoff
            && (member.is_none() || write.member.is_none() || write.member.as_deref() == member)
        {
            out.push(&write.value);
        }
    }
}

pub(super) fn is_stored_operation(
    stored_spans: &[(u32, u32, Option<CallableId>)],
    site: &ResolvedCallSite,
    call: Option<&ValueCall>,
) -> bool {
    stored_spans.iter().any(|&(start, end, owner)| {
        site.offset >= start
            && site.offset < end
            && (site.offset == start
                || call.is_some_and(|call| call.bound)
                || site.caller_id != owner)
    })
}

pub(super) fn followed_builtin(
    env: &FileEnv<'_>,
    site: &ResolvedCallSite,
    call: &ValueCall,
    context: CallbackContext,
    owned_method: bool,
) -> Option<BuiltinCall> {
    if call.bound {
        return None;
    }
    if site.invocation == InvocationKind::Construct {
        return builtins::is_promise_constructor(env, call).then_some(builtins::PROMISE_EXECUTOR);
    }
    match &site.target {
        ResolvedCallTarget::Global { name } => builtins::global_target_callbacks(name),
        ResolvedCallTarget::Unknown
            if !env.scoped_handle_calls.contains(&(call.offset, call.end))
                && (!owned_method
                    || !matches!(&call.callee,
                ValueExpression::Member(_, method) if matches!(method.as_str(), "then" | "catch" | "finally"))) =>
        {
            classify_builtin_site(env, site, call, context.tx_owner, 0)
        }
        _ => None,
    }
}

pub(super) fn is_owned_handle_call(env: &FileEnv<'_>, call: &ValueCall, depth: u8) -> bool {
    if env.scoped_handle_calls.contains(&(call.offset, call.end)) {
        return true;
    }
    if depth > 6 {
        return false;
    }
    let ValueExpression::Member(receiver, _) = &call.callee else {
        return false;
    };
    let inner = match receiver.as_ref() {
        ValueExpression::Call(start, end) => Some((*start, *end)),
        ValueExpression::Awaited(expr) => match expr.as_ref() {
            ValueExpression::Call(start, end) => Some((*start, *end)),
            _ => None,
        },
        _ => None,
    };
    inner
        .and_then(|span| env.calls_by_span.get(&span).copied())
        .is_some_and(|call| is_owned_handle_call(env, call, depth + 1))
}
