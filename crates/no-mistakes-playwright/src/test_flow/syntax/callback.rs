mod builtins;
mod tracks;
use super::patterns::{
    collect_assignment_symbols, collect_binding_symbols, collect_for_of_head_symbols,
    collect_param_symbols,
};
use crate::test_flow::{CallbackKind, CallbackParamUse};
use no_mistakes_ts_facts::fx::FxHashSet;
use oxc_ast::ast::{
    ArrowFunctionBody, AssignmentExpression, AwaitExpression, CallExpression, Expression,
    ForOfStatement, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::{Semantic, SymbolId};

const ROUTE_METHODS: &[&str] = &[
    "continue", "fulfill", "abort", "fallback", "fetch", "request",
];
const EVENT_VALUE_METHODS: &[&str] = &["status", "ok", "method", "accept", "dismiss"];

pub(super) fn param_use(expr: &Expression<'_>, semantic: &Semantic<'_>) -> CallbackParamUse {
    let (is_async, params, arrow_body, fn_body) = match expr.get_inner_expression() {
        Expression::ArrowFunctionExpression(arrow) => {
            (arrow.r#async, &arrow.params, Some(&arrow.body), None)
        }
        Expression::FunctionExpression(func) => {
            (func.r#async, &func.params, None, func.body.as_ref())
        }
        _ => return CallbackParamUse::default(),
    };
    let symbols = collect_param_symbols(params, semantic);
    if symbols.is_empty() {
        return CallbackParamUse {
            is_async,
            ..CallbackParamUse::default()
        };
    }
    let mut finder = CallbackParamFinder {
        semantic,
        tracked: symbols.into_iter().collect(),
        constructed: FxHashSet::default(),
        is_async,
        await_depth: 0,
        found_unawaited: false,
        kind: CallbackKind::Safe,
    };
    match (arrow_body, fn_body) {
        (Some(ArrowFunctionBody::FunctionBody(body)), _) | (_, Some(body)) => {
            finder.visit_function_body(body);
        }
        (Some(other), _) => {
            if let Some(expr) = other.as_expression() {
                finder.visit_expression(expr);
            }
        }
        _ => {}
    }
    CallbackParamUse {
        unawaited: finder.found_unawaited,
        kind: finder.kind,
        is_async,
    }
}

fn is_safe_callback_method(name: &str) -> bool {
    ROUTE_METHODS.contains(&name)
        || EVENT_VALUE_METHODS.contains(&name)
        || crate::test_flow::LOCATORS.contains(&name)
        || crate::test_flow::containers::is_state_read(name)
        || crate::test_flow::evaluate::handles::is_handle_producer(name)
}

fn is_playwright_op_method(name: &str) -> bool {
    crate::test_flow::ACTIONS.contains(&name)
        || crate::test_flow::evaluate::handles::is_listener(name)
        || matches!(
            name,
            "then"
                | "catch"
                | "finally"
                | "down"
                | "up"
                | "insertText"
                | "wheel"
                | "waitForURL"
                | "waitForResponse"
                | "waitForRequest"
                | "waitForLoadState"
                | "waitForFunction"
                | "waitForNavigation"
                | "waitFor"
                | "evaluate"
                | "evaluateHandle"
                | "goBack"
                | "goForward"
                | "setContent"
                | "dispatchEvent"
                | "focus"
                | "close"
                | "route"
                | "routeFromHAR"
                | "unroute"
                | "unrouteAll"
        )
}

struct CallbackParamFinder<'a, 'ast> {
    semantic: &'a Semantic<'ast>,
    tracked: FxHashSet<SymbolId>,
    constructed: FxHashSet<SymbolId>,
    is_async: bool,
    await_depth: usize,
    found_unawaited: bool,
    kind: CallbackKind,
}

impl CallbackParamFinder<'_, '_> {
    fn callee_may_navigate(&self, call: &CallExpression<'_>, may_be_async: bool) -> bool {
        let callee = call.callee.get_inner_expression();
        let Expression::StaticMemberExpression(member) = callee else {
            return may_be_async && self.expr_tracks_handle(callee);
        };
        let name = member.property.name.as_str();
        self.expr_tracks_handle(&member.object)
            && (matches!(name, "goto" | "reload")
                || (may_be_async && !is_safe_callback_method(name)))
    }

    fn callee_is_playwright_op(&self, call: &CallExpression<'_>) -> bool {
        let callee = call.callee.get_inner_expression();
        let Expression::StaticMemberExpression(member) = callee else {
            return self.expr_tracks_handle(callee);
        };
        let name = member.property.name.as_str();
        self.expr_tracks_handle(&member.object)
            && !is_safe_callback_method(name)
            && (is_playwright_op_method(name) || self.expr_is_constructed(&member.object))
    }
}

impl<'ast> Visit<'ast> for CallbackParamFinder<'_, 'ast> {
    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'ast>) {
        if let Some(init) = &decl.init {
            if self.expr_tracks_handle(init) {
                let symbols = collect_binding_symbols(&decl.id, self.semantic);
                if self.expr_is_constructed(init) {
                    self.constructed.extend(symbols.iter().copied());
                }
                self.tracked.extend(symbols);
            }
        }
        walk::walk_variable_declarator(self, decl);
    }

    fn visit_assignment_expression(&mut self, assign: &AssignmentExpression<'ast>) {
        if self.expr_tracks_handle(&assign.right) {
            let symbols = collect_assignment_symbols(&assign.left, self.semantic);
            if self.expr_is_constructed(&assign.right) {
                self.constructed.extend(symbols.iter().copied());
            }
            self.tracked.extend(symbols);
        }
        walk::walk_assignment_expression(self, assign);
    }

    fn visit_for_of_statement(&mut self, stmt: &ForOfStatement<'ast>) {
        if self.expr_tracks_handle(&stmt.right) {
            self.tracked
                .extend(collect_for_of_head_symbols(&stmt.left, self.semantic));
        }
        walk::walk_for_of_statement(self, stmt);
    }

    fn visit_await_expression(&mut self, expr: &AwaitExpression<'ast>) {
        self.await_depth += 1;
        walk::walk_await_expression(self, expr);
        self.await_depth -= 1;
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'ast>) {
        let is_console = builtins::is_console_call(call, self.semantic);
        let unawaited_async = self.await_depth > 0 || (self.is_async && !is_console);
        let tracked_non_builtin_arg = self.args_track_handle(&call.arguments)
            && !builtins::is_sync_builtin_call(call, self.semantic);
        if self.callee_may_navigate(call, unawaited_async)
            || (unawaited_async && tracked_non_builtin_arg)
        {
            self.found_unawaited = true;
            self.kind = CallbackKind::PendingOp;
        } else if !is_console {
            if self.callee_is_playwright_op(call) || tracked_non_builtin_arg {
                self.kind = CallbackKind::PendingOp;
            } else if self.callee_may_navigate(call, true) {
                self.kind = self.kind.max(CallbackKind::Awaited);
            }
        }
        walk::walk_call_expression(self, call);
    }
}
