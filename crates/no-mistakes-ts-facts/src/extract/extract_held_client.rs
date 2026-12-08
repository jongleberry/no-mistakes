use super::extract_held_client_helpers::{
    awaited_connect_span, collect_awaited_calls, find_straight_line_release,
};
use super::ImportCollector;
use crate::extract::CallableId;
use crate::fx::{FxHashMap, FxHashSet};
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    AwaitExpression, BindingPattern, Expression, Statement, VariableDeclarationKind,
};

/// Straight-line `const client = await <pool>.connect()` ... `client.release()` hold span.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldClientCheckout {
    pub owner: Option<CallableId>,
    pub connect_call_start: u32,
    pub connect_call_end: u32,
    pub hold_start: u32,
    pub hold_end: u32,
}

/// Opt-in facts collected for cross-module PostgreSQL held-client analysis.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HeldClientFacts {
    pub enabled: bool,
    /// Links `(scope, binding_name)` of an immutable binding initialized directly
    /// by `new ...(...)` to `(new_expr.span.start, new_expr.span.end)`.
    pub binding_constructs: FxHashMap<(usize, String), (u32, u32)>,
    /// Links a callable to `(new_expr.span.start, new_expr.span.end)` for `return new ...(...)`.
    pub return_constructs: FxHashMap<CallableId, Vec<(u32, u32)>>,
    /// Straight-line `pool.connect()` / `client.release()` hold regions.
    pub checkouts: Vec<HeldClientCheckout>,
    /// Spans `(start, end)` of call expressions directly awaited (including `Promise.all([...])`).
    pub awaited_calls: FxHashSet<(u32, u32)>,
}

impl ImportCollector {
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
        let owner = self.current_function_id();
        for (idx, stmt) in statements.iter().enumerate() {
            let Statement::VariableDeclaration(decl) = stmt else {
                continue;
            };
            if !matches!(
                decl.kind,
                VariableDeclarationKind::Const
                    | VariableDeclarationKind::Using
                    | VariableDeclarationKind::AwaitUsing
            ) {
                continue;
            }
            for declarator in &decl.declarations {
                let BindingPattern::BindingIdentifier(ident) = &declarator.id else {
                    continue;
                };
                let Some(init) = &declarator.init else {
                    continue;
                };
                let Some((connect_call_start, connect_call_end)) = awaited_connect_span(init)
                else {
                    continue;
                };
                if let Some(hold_end) =
                    find_straight_line_release(&statements[idx + 1..], ident.name.as_str())
                {
                    self.value_flow
                        .held_client
                        .checkouts
                        .push(HeldClientCheckout {
                            owner,
                            connect_call_start,
                            connect_call_end,
                            hold_start: declarator.span.end,
                            hold_end,
                        });
                }
            }
        }
    }
}
