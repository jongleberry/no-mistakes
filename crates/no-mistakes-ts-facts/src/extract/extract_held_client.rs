use super::extract_held_client_closure::record_closure_guards;
use super::extract_held_client_flow::Flow;
use super::extract_held_client_flow_exits::Exits;
use super::extract_held_client_helpers::{collect_awaited_calls, suspension_end};
use super::ImportCollector;
use crate::extract::CallableId;
use crate::fx::{FxHashMap, FxHashSet};
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{AwaitExpression, BindingPattern, Expression, Statement};

/// Span where `client_names` from `await <pool>.connect()` may still be checked out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldClientCheckout {
    pub owner: Option<CallableId>,
    pub client_names: Vec<String>,
    /// Declaring lexical scope of each entry in `client_names`, in the same order.
    /// `None` when the name does not resolve to a local lexical binding.
    pub client_scopes: Vec<Option<usize>>,
    /// Aliases hidden by a nested redeclaration (only closed-over helpers release them)
    /// and their declaring scopes.
    pub hidden_names: Vec<String>,
    pub hidden_scopes: Vec<Option<usize>>,
    pub connect_call_start: u32,
    pub connect_call_end: u32,
    pub hold_start: u32,
    pub hold_end: u32,
}

/// Same-file helper that releases a closed-over binding before a later checkout or external call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldClosureGuard {
    pub owner: CallableId,
    pub name: String,
    /// Declaring lexical scope of the released binding, resolved from the helper.
    /// `None` when the name does not resolve to a local lexical binding.
    pub name_scope: Option<usize>,
    pub last_release: u32,
    pub immediate_call: Option<u32>,
    pub after_release: Vec<u32>,
    /// Disjoint statement spans reached only after release, in source order.
    pub released_regions: Vec<(u32, u32)>,
    /// Branch spans that end in a bare `return` outside any `try`, so a write
    /// inside them cannot reach a later release.
    pub exited_regions: Vec<(u32, u32)>,
}

/// Opt-in facts collected for cross-module PostgreSQL held-client analysis.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HeldClientFacts {
    pub enabled: bool,
    /// Direct writes to an outer binding by each helper.
    pub capture_writes: FxHashMap<CallableId, FxHashMap<String, Vec<u32>>>,
    pub reassigned: FxHashSet<CallableId>,
    pub array_receivers: FxHashSet<(u32, u32)>,
    /// (direct await, earliest guaranteed await including branching operands).
    pub first_suspension: FxHashMap<CallableId, (u32, u32)>,
    /// Links `(scope, binding_name)` of an immutable binding initialized directly
    /// by `new ...(...)` to `(new_expr.span.start, new_expr.span.end)`.
    pub binding_constructs: FxHashMap<(usize, String), (u32, u32)>,
    /// Links a callable to `(new_expr.span.start, new_expr.span.end)` for `return new ...(...)`.
    pub return_constructs: FxHashMap<CallableId, Vec<(u32, u32)>>,
    /// `pool.connect()` / `client.release()` regions, including branch and loop interiors.
    pub checkouts: Vec<HeldClientCheckout>,
    /// Helpers that release a closed-over client before a pool or external call.
    pub closure_guards: Vec<HeldClosureGuard>,
    /// Spans `(start, end)` of call expressions directly awaited (including `Promise.all([...])`).
    pub awaited_calls: FxHashSet<(u32, u32)>,
}

impl ImportCollector {
    pub(super) fn note_held_capture_write(&mut self, depth: usize, name: &str, offset: u32) {
        // Parameters and local declarations belong to the current function.
        // Parameter invalidation already accounts for their argument mapping.
        if depth >= self.var_scope_stack.last().copied().unwrap_or(0) {
            return;
        }
        if let Some(owner) = self.current_function_id() {
            self.value_flow
                .held_client
                .capture_writes
                .entry(owner)
                .or_default()
                .entry(name.to_owned())
                .or_default()
                .push(offset);
        }
    }

    pub(super) fn note_held_client_binding(
        &mut self,
        pattern: &BindingPattern<'_>,
        init: &Expression<'_>,
    ) {
        if !self.value_flow.held_client.enabled {
            return;
        }
        let BindingPattern::BindingIdentifier(ident) = pattern else {
            return;
        };
        let Expression::NewExpression(new_expr) = unwrap_ts_wrappers(init) else {
            return;
        };
        let scope = self.current_lexical_scope_id();
        self.value_flow.held_client.binding_constructs.insert(
            (scope, ident.name.to_string()),
            (new_expr.span.start, new_expr.span.end),
        );
    }

    pub(super) fn note_held_client_return(&mut self, expr: &Expression<'_>) {
        if !self.value_flow.held_client.enabled {
            return;
        }
        let Some(owner) = self.current_function_id() else {
            return;
        };
        let Expression::NewExpression(new_expr) = unwrap_ts_wrappers(expr) else {
            return;
        };
        self.value_flow
            .held_client
            .return_constructs
            .entry(owner)
            .or_default()
            .push((new_expr.span.start, new_expr.span.end));
    }

    pub(super) fn note_array_receiver(&mut self, call: &oxc_ast::ast::CallExpression<'_>) {
        let facts = &mut self.value_flow.held_client;
        if facts.enabled {
            if let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) {
                if matches!(
                    unwrap_ts_wrappers(&member.object),
                    Expression::ArrayExpression(_)
                ) {
                    facts
                        .array_receivers
                        .insert((call.span.start, call.span.end));
                }
            }
        }
    }

    pub(super) fn note_held_client_await(&mut self, await_expr: &AwaitExpression<'_>) {
        if !self.value_flow.held_client.enabled {
            return;
        }
        let promise_is_global = self.callee_binding_scope("Promise").is_none();
        collect_awaited_calls(
            &await_expr.argument,
            promise_is_global,
            &mut self.value_flow.held_client.awaited_calls,
        );
    }

    pub(super) fn note_held_client_checkouts(&mut self, statements: &[Statement<'_>]) {
        if !self.value_flow.held_client.enabled {
            return;
        }
        let key = statements.as_ptr() as usize;
        if !self.held_client_covered.insert(key) {
            // An enclosing list already collected this block's checkouts without
            // a scope; the collector is inside the block now, so record it.
            let scope = self.current_lexical_scope_id();
            super::extract_held_client_block_scopes::resolve_block_local_scopes(
                &mut self.value_flow.held_client.checkouts,
                statements,
                scope,
            );
            return;
        }
        if let Some(owner) = self.current_function_id() {
            if self.held_client_guarded.insert(owner) {
                if let Some(end) = statements.iter().find_map(suspension_end) {
                    self.value_flow
                        .held_client
                        .first_suspension
                        .insert(owner, end);
                }
                record_closure_guards(statements, owner, self);
            }
        }
        let owner = self.current_function_id();
        let before = self.value_flow.held_client.checkouts.len();
        Flow {
            owner,
            out: &mut self.value_flow.held_client.checkouts,
            seen: &mut self.held_client_covered,
            track_throws: false,
            replaying_finalizer: false,
            replaying_loop: false,
            write_counts: crate::fx::FxHashMap::default(),
        }
        .list(statements, &mut Vec::new(), &mut Exits::default());
        let mut resolved: FxHashMap<String, Option<usize>> = FxHashMap::default();
        for name in self.value_flow.held_client.checkouts[before..]
            .iter()
            .flat_map(|checkout| checkout.client_names.iter().chain(&checkout.hidden_names))
        {
            resolved
                .entry(name.clone())
                .or_insert_with(|| self.callee_binding_scope(name));
        }
        super::extract_held_client_scope_names::apply_checkout_scopes(
            &mut self.value_flow.held_client.checkouts,
            statements,
            before,
            &resolved,
        );
    }
}
