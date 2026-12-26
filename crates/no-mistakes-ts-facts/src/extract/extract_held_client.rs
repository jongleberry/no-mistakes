use super::extract_held_client_closure::record_closure_guards;
use super::extract_held_client_flow::Flow;
use super::extract_held_client_flow_exits::Exits;
use super::extract_held_client_helpers::suspension_end;
use super::extract_held_client_local_release::nonthrowing_calls;
use super::ImportCollector;
use crate::extract::CallableId;
use crate::fx::{FxHashMap, FxHashSet};
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, Expression, Statement};

/// Span where `client_names` from `await <pool>.connect()` may still be checked out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldClientCheckout {
    pub owner: Option<CallableId>,
    pub client_names: Vec<String>,
    /// Declaring scopes in `client_names` order, or `None` for unresolved names.
    pub client_scopes: Vec<Option<usize>>,
    /// Aliases hidden by a nested redeclaration and their declaring scopes.
    pub hidden_names: Vec<String>,
    pub hidden_scopes: Vec<Option<usize>>,
    pub connect_call_start: u32,
    pub connect_call_end: u32,
    pub hold_start: u32,
    pub hold_end: u32,
    pub factory_end_methods: Option<std::sync::Arc<[String]>>,
}

/// Same-file helper that releases a closed-over binding before a later checkout or external call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldClosureGuard {
    pub owner: CallableId,
    pub name: String,
    /// Declaring lexical scope of the released binding, or `None` if unresolved.
    pub name_scope: Option<usize>,
    pub last_release: u32,
    pub immediate_call: Option<u32>,
    /// This alternate guard applies only at (helper call, resolved fresh connect).
    pub requires_checkout: Option<(u32, u32)>,
    pub after_release: Vec<u32>,
    /// Disjoint statement spans reached only after release, in source order.
    pub released_regions: Vec<(u32, u32)>,
    /// Branch spans ending in bare `return` outside `try`, unreachable by a later release.
    pub exited_regions: Vec<(u32, u32)>,
}

/// Opt-in facts collected for cross-module PostgreSQL held-client analysis.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HeldClientFacts {
    pub enabled: bool,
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
    /// Calls returned from a transaction callback, directly or through a saved binding, that may resume during the hold.
    pub callback_joins: FxHashSet<(u32, u32)>,
    /// Spans of call results with no possible consumer.
    pub detached_results: FxHashSet<(u32, u32)>,
    /// Direct awaits, combinator joins and saved calls that can resume during a local checkout.
    pub awaited_calls: FxHashSet<(u32, u32)>,
    pub class: super::extract_held_client_fields::HeldClassFacts,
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
        self.note_held_client_returned_expr(expr);
        if let (Some(owner), Expression::NewExpression(new_expr)) =
            (self.current_function_id(), unwrap_ts_wrappers(expr))
        {
            let facts = &mut self.value_flow.held_client;
            facts
                .return_constructs
                .entry(owner)
                .or_default()
                .push((new_expr.span.start, new_expr.span.end));
        }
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

    pub(super) fn note_held_client_checkouts(&mut self, statements: &[Statement<'_>]) {
        if !self.value_flow.held_client.enabled {
            return;
        }
        let key = statements.as_ptr() as usize;
        if !self.held_client_covered.insert(key) {
            let scope = self.current_lexical_scope_id();
            self.held_client_slots
                .resolve(key, scope, &mut self.value_flow.held_client.checkouts);
            return;
        }
        let owner = self.current_function_id();
        if let Some(owner) = owner {
            if self.held_client_guarded.insert(owner) {
                if let Some(end) = statements.iter().find_map(suspension_end) {
                    self.value_flow
                        .held_client
                        .first_suspension
                        .insert(owner, end);
                }
                super::extract_held_client_closure::fresh::index(statements, self);
                record_closure_guards(statements, owner, self);
            }
        }
        let before = self.value_flow.held_client.checkouts.len();
        let nonthrowing = owner.map_or_else(Default::default, |_| nonthrowing_calls(statements));
        let mut flow = Flow {
            checkout_methods: &self.checkout_methods,
            factory_end_groups: &self.factory_end_groups,
            scope_ids: (0, 1),
            bindings: Default::default(),
            owner,
            out: &mut self.value_flow.held_client.checkouts,
            back_edges: &mut self.held_client_back_edges,
            seen: &mut self.held_client_covered,
            track_throws: false,
            replaying_finalizer: false,
            replaying_loop: false,
            object_constants: Default::default(),
            nonthrowing_releases: nonthrowing,
            write_counts: Default::default(),
        };
        flow.list(statements, &mut Vec::new(), &mut Exits::default());
        let bindings = flow.bindings;
        let resolved = super::extract_held_client_block_scopes::outer_scopes(self, before);
        self.held_client_slots.index(
            key,
            before,
            &mut self.value_flow.held_client.checkouts[before..],
            bindings,
            &resolved,
        );
    }
}
