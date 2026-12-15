use super::analyze::{CallKey, Context};
use super::builtins::{self, BuiltinCall};
use super::host::{TransactionFileFacts, TransactionRuleHost};
use super::reexports;
use crate::call_graph::CallSiteView;
use no_mistakes_ts_facts::extract::{CallableId, ImportedBinding, ValueCall, ValueExpression};
use no_mistakes_ts_facts::fx::{FxHashMap, FxHashSet};
use std::path::Path;

#[path = "receivers_local.rs"]
mod local;

pub(super) use super::receivers_sets::{
    array_returns, invalidated_locals, is_callback_param_handle, is_param_expr,
    nested_member_writes, single_uses, structural_params, written_members,
};

pub(super) struct FileEnv<'a, H: TransactionRuleHost> {
    pub(super) ctx: &'a Context<'a, H>,
    pub(super) file: &'a Path,
    pub(super) file_facts: TransactionFileFacts<'a>,
    pub(super) imports: FxHashMap<&'a str, &'a ImportedBinding>,
    pub(super) calls_by_span: FxHashMap<(u32, u32), &'a ValueCall>,
    pub(super) sites_by_key: FxHashMap<CallKey<'a>, Vec<&'a H::Site>>,
    pub(super) single_uses: FxHashSet<(usize, &'a str)>,
    pub(super) array_returns: FxHashSet<CallableId>,
    pub(super) builtin_construct_offsets: FxHashSet<u32>,
    pub(super) params: FxHashSet<(usize, &'a str)>,
    pub(super) promise_settler_params: FxHashSet<(CallableId, usize, &'a str)>,
    pub(super) callback_params: FxHashSet<(CallableId, usize, &'a str)>,
    pub(super) publisher_typed_params: FxHashSet<(usize, &'a str)>,
    pub(super) local_bindings: FxHashMap<(usize, &'a str), &'a ValueExpression>,
    pub(super) local_callables: FxHashMap<(usize, &'a str), CallableId>,
    pub(super) structural_params: FxHashSet<(usize, &'a str)>,
    pub(super) invalidated_locals: FxHashSet<(usize, &'a str)>,
    pub(super) written_members: FxHashSet<(usize, &'a str, Option<&'a str>)>,
    pub(super) nested_member_writes: FxHashSet<(usize, &'a str, Option<&'a str>)>,
    pub(super) scoped_handle_calls: FxHashSet<(u32, u32)>,
}

impl<H: TransactionRuleHost> FileEnv<'_, H> {
    pub(super) fn is_tagged(&self, call: &ValueCall) -> bool {
        self.file_facts
            .value_flow
            .tagged_templates
            .contains_key(&(call.offset, call.end))
    }

    pub(super) fn local_callable(&self, scope: usize, name: &str) -> Option<CallableId> {
        self.local_callables.get(&(scope, name)).copied()
    }

    pub(super) fn is_promise_settler_param(
        &self,
        owner: Option<CallableId>,
        expr: &ValueExpression,
    ) -> bool {
        let Some(owner) = owner else {
            return false;
        };
        matches!(expr, ValueExpression::Named { name, scope: Some(scope), .. }
            if self.promise_settler_params.contains(&(owner, *scope, name.as_str())))
    }

    pub(super) fn has_member_write(&self, scope: usize, name: &str, member: &str) -> bool {
        self.written_members.contains(&(scope, name, Some(member)))
            || self.written_members.contains(&(scope, name, None))
    }
}

pub(super) fn classify_builtin_site<H: TransactionRuleHost>(
    env: &FileEnv<'_, H>,
    site: &H::Site,
    call: &ValueCall,
    tx_owner: CallableId,
    depth: u8,
) -> Option<BuiltinCall> {
    let ValueExpression::Member(receiver, method) = &call.callee else {
        return None;
    };
    if env.is_tagged(call) {
        return matches!(
            receiver.as_ref(),
            ValueExpression::Named { name, scope: None, .. }
                if name == "String" && method == "raw" && !env.imports.contains_key("String")
        )
        .then(|| builtins::global_static_call("String", "raw"))
        .flatten();
    }
    if let ValueExpression::Named {
        name, scope: None, ..
    } = receiver.as_ref()
    {
        if !env.imports.contains_key(name.as_str()) {
            return builtins::global_static_call(name, method);
        }
    }
    if let ValueExpression::Named {
        name,
        scope: Some(scope),
        ..
    } = receiver.as_ref()
    {
        if env.structural_params.contains(&(*scope, name.as_str()))
            || env.has_member_write(*scope, name, method)
        {
            return None;
        }
    }
    let builtin = builtins::proto_method_call(method)?;
    if returned_or_typed_from_publisher(env, site) {
        return None;
    }
    if env.file_facts.builtin_receiver_calls.contains(&call.offset) {
        return Some(builtin);
    }
    (local::direct_array_result(env, receiver)
        || is_local_or_builtin_receiver(env, receiver, method, call.offset, tx_owner, depth))
    .then_some(builtin)
}

fn returned_or_typed_from_publisher<H: TransactionRuleHost>(
    env: &FileEnv<'_, H>,
    site: &H::Site,
) -> bool {
    let mods = &env.ctx.targets.publisher_modules;
    site.returned_member_from()
        .iter()
        .map(|(m, _, _)| m.as_str())
        .chain(site.typed_from().iter().map(|(m, _)| m.as_str()))
        .any(|m| reexports::reaches_module(env.ctx, env.file, m, None, mods))
}

fn is_local_or_builtin_receiver<H: TransactionRuleHost>(
    env: &FileEnv<'_, H>,
    expr: &ValueExpression,
    method: &str,
    call_offset: u32,
    tx_owner: CallableId,
    depth: u8,
) -> bool {
    if depth > 4 {
        return false;
    }
    match expr {
        ValueExpression::Named {
            name,
            scope: Some(scope),
            ..
        } => local::is_clean_scoped_local(env, *scope, name, method, call_offset, tx_owner, depth),
        ValueExpression::Named {
            name, scope: None, ..
        } => {
            !env.imports.contains_key(name.as_str())
                && builtins::GLOBAL_STATIC_OBJECTS.contains(&name.as_str())
        }
        ValueExpression::Member(inner, _) => {
            !local::is_opaque_handle_result(env, inner)
                && is_local_or_builtin_receiver(env, inner, method, call_offset, tx_owner, depth)
        }
        ValueExpression::Array(..) => true,
        ValueExpression::Awaited(inner) => {
            is_local_or_builtin_receiver(env, inner, method, call_offset, tx_owner, depth)
        }
        ValueExpression::Nullish(left, right)
        | ValueExpression::Default(left, right)
        | ValueExpression::Either(left, right)
        | ValueExpression::ShortCircuit(_, left, right) => {
            [left.as_ref(), right.as_ref()].into_iter().all(|arm| {
                matches!(arm, ValueExpression::Null | ValueExpression::Undefined)
                    || is_local_or_builtin_receiver(env, arm, method, call_offset, tx_owner, depth)
            })
        }
        ValueExpression::Derived(parts) => {
            !parts.iter().any(|p| local::expr_is_import(p, &env.imports))
        }
        ValueExpression::Call(start, end) => {
            local::inner_call_is_clean(env, *start, *end, tx_owner, depth)
        }
        ValueExpression::Unknown => env.builtin_construct_offsets.contains(&call_offset),
        _ => false,
    }
}
