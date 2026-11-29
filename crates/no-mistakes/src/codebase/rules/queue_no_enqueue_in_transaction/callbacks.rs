use super::builtins::{self, BuiltinCall, CallbackSlot};
use super::callbacks_deferred::CallbackContext;
use super::options::Api;
use super::receivers::{is_param_expr, FileEnv};
use super::reexports::{resolve_imported_expr, ResolvedApi};
use super::{finding, scoped_finding, unanalyzable};
use crate::codebase::dependencies::extract::{CallableId, ValueCall, ValueExpression};
use crate::codebase::dependencies::graph::ResolvedCallSite;
use crate::codebase::rules::analysis_policy::AnalysisDiagnostics;
use crate::codebase::rules::RuleFinding;
use crate::fx::FxHashSet;

pub(super) struct CallbackWalk<'a> {
    pub(super) worklist: Vec<(CallableId, CallbackContext)>,
    pub(super) visited: FxHashSet<(CallableId, CallbackContext)>,
    pub(super) reported: FxHashSet<(u32, String)>,
    pub(super) defer_async: bool,
    pub(super) diagnostics: &'a mut AnalysisDiagnostics,
}

impl CallbackWalk<'_> {
    pub(super) fn report_publish(
        &mut self,
        env: &FileEnv<'_>,
        site: &ResolvedCallSite,
        api: Api<'_>,
    ) {
        let item = if self.defer_async {
            scoped_finding(env.ctx, site, api)
        } else {
            finding(env.ctx, site, api)
        };
        self.push_unique(site, item);
    }

    pub(super) fn report_unanalyzable(
        &mut self,
        env: &FileEnv<'_>,
        site: &ResolvedCallSite,
        reason: &str,
    ) {
        let item = unanalyzable(env.ctx, site, reason);
        if self.mark(site, &item) {
            self.diagnostics.unanalyzable(env.ctx.policy, item);
        }
    }

    fn push_unique(&mut self, site: &ResolvedCallSite, item: RuleFinding) {
        if self.mark(site, &item) {
            self.diagnostics.findings.push(item);
        }
    }

    fn mark(&mut self, site: &ResolvedCallSite, item: &RuleFinding) -> bool {
        self.reported.insert((site.offset, item.message.clone()))
    }

    pub(super) fn inspect_builtin(
        &mut self,
        env: &FileEnv<'_>,
        site: &ResolvedCallSite,
        call: &ValueCall,
        builtin: BuiltinCall,
        context: CallbackContext,
    ) {
        for &index in builtin.callbacks {
            if call.spread_at.is_some_and(|spread| spread <= index) {
                self.report_unanalyzable(env, site,
                    "built-in call inside transaction callback has a spread argument at or before its callback slot; pass arguments positionally so callbacks can be checked");
                return;
            }
            if let Some(arg) = callback_argument(env, call, index) {
                self.inspect_arg(env, site, arg, builtin.slot, context, 0);
            }
        }
    }

    fn inspect_arg(
        &mut self,
        env: &FileEnv<'_>,
        site: &ResolvedCallSite,
        arg: &ValueExpression,
        slot: CallbackSlot,
        context: CallbackContext,
        depth: u8,
    ) {
        if depth > 4 {
            self.emit_unprovable(env, site);
            return;
        }
        match arg {
            ValueExpression::Callable(cb) => {
                if env.file_facts.value_flow.generator_callables.contains(cb) {
                    self.report_unanalyzable(env, site,
                        "built-in callback inside transaction is a generator function, whose execution timing cannot be proved; use a regular or async inline callback");
                    return;
                }
                let callback = (
                    *cb,
                    CallbackContext {
                        tx_owner: context.tx_owner,
                        promise_executor: slot == CallbackSlot::PromiseExecutor,
                        deferred: self.site_is_deferred(env, site, context),
                    },
                );
                if self.visited.insert(callback) {
                    self.worklist.push(callback);
                }
            }
            ValueExpression::Undefined
            | ValueExpression::Null
            | ValueExpression::Array(..)
            | ValueExpression::Object(..) => {}
            ValueExpression::Unknown if slot == CallbackSlot::Optional => {}
            ValueExpression::Either(left, right) => {
                for arm in [left, right] {
                    self.inspect_arg(env, site, arm, slot, context, depth + 1);
                }
            }
            ValueExpression::Derived(parts) if slot == CallbackSlot::Optional => {
                for part in parts.iter() {
                    self.inspect_arg(env, site, part, slot, context, depth + 1);
                }
            }
            ValueExpression::Named { .. } | ValueExpression::Member(..) => {
                self.inspect_named_or_member(env, site, arg, slot, context, depth);
            }
            _ => self.emit_unprovable(env, site),
        }
    }

    fn inspect_named_or_member(
        &mut self,
        env: &FileEnv<'_>,
        site: &ResolvedCallSite,
        arg: &ValueExpression,
        slot: CallbackSlot,
        context: CallbackContext,
        depth: u8,
    ) {
        if is_param_expr(arg, context.tx_owner, &env.callback_params)
            || (context.promise_executor && env.is_promise_settler_param(site.caller_id, arg))
            || builtins::is_builtin_global_fn(arg, &env.imports)
        {
            return;
        }
        if let Some(imported) = resolve_imported_expr(env, arg) {
            match imported {
                ResolvedApi::Target(..) if self.site_is_deferred(env, site, context) => {
                    self.report_deferred(env, site);
                }
                ResolvedApi::Target(spec, export) => {
                    self.report_publish(env, site, (spec.as_str(), export.as_str()));
                }
                ResolvedApi::Unanalyzable => self.emit_unprovable(env, site),
                ResolvedApi::Other => {}
            }
            return;
        }
        if let ValueExpression::Named {
            name,
            scope: Some(scope),
            ..
        } = arg
        {
            if env.invalidated_locals.contains(&(*scope, name.as_str())) {
                self.emit_unprovable(env, site);
                return;
            }
            if let Some(cb) = env.local_callable(*scope, name) {
                self.inspect_arg(
                    env,
                    site,
                    &ValueExpression::Callable(cb),
                    slot,
                    context,
                    depth + 1,
                );
                return;
            }
            if let Some(bound) = env.local_bindings.get(&(*scope, name.as_str())) {
                if !matches!(bound, ValueExpression::Unknown) {
                    self.inspect_arg(env, site, bound, slot, context, depth + 1);
                    return;
                }
            }
        }
        if slot != CallbackSlot::Optional {
            self.emit_unprovable(env, site);
        }
    }

    fn emit_unprovable(&mut self, env: &FileEnv<'_>, site: &ResolvedCallSite) {
        self.report_unanalyzable(env, site,
            "built-in callback inside transaction cannot be proved not to publish; pass an inline callback or move publishes after commit");
    }
}

pub(super) fn callback_argument<'a>(
    env: &FileEnv<'a>,
    call: &'a ValueCall,
    index: usize,
) -> Option<&'a ValueExpression> {
    env.file_facts
        .value_flow
        .callback_arguments
        .get(&(call.offset, call.end, index))
        .or_else(|| call.arguments.get(index))
}
