mod builtins;
pub(in crate::test_flow) use builtins::{console_method, is_sync_builtin_call};
mod collections;
mod formatter;
mod methods;
mod provenance;
mod tracks;
use super::patterns::{
    collect_assignment_symbols, collect_binding_symbols, collect_for_of_head_symbols,
};
use crate::test_flow::CallbackKind;
use no_mistakes_ts_facts::fx::FxHashSet;
use oxc_ast::ast::{
    AssignmentExpression, AwaitExpression, CallExpression, Expression, ForOfStatement,
    NewExpression, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::{Semantic, SymbolId};

const ROUTE_METHODS: &[&str] = &[
    "continue", "fulfill", "abort", "fallback", "fetch", "request",
];
const EVENT_VALUE_METHODS: &[&str] = &["status", "ok", "method", "accept", "dismiss"];

mod parameters;
pub(in crate::test_flow) use parameters::{method_use, param_use};

fn is_safe_callback_method(name: &str, constructed: bool) -> bool {
    (!constructed && (ROUTE_METHODS.contains(&name) || EVENT_VALUE_METHODS.contains(&name)))
        || crate::test_flow::LOCATORS.contains(&name)
        || crate::test_flow::containers::is_state_read(name)
        || crate::test_flow::evaluate::handles::is_handle_producer(name)
}

struct CallbackParamFinder<'a, 'ast> {
    semantic: &'a Semantic<'ast>,
    tracked: FxHashSet<SymbolId>,
    value_params: FxHashSet<SymbolId>,
    constructed: FxHashSet<SymbolId>,
    is_async: bool,
    await_depth: usize,
    mapper_depth: usize,
    found_unawaited: bool,
    kind: CallbackKind,
}

impl CallbackParamFinder<'_, '_> {
    fn record_event_method(&mut self, call: &CallExpression<'_>) {
        let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
            return;
        };
        let event = match member.property.name.as_str() {
            "status" | "ok" => CallbackKind::Response,
            "method" => CallbackKind::Request,
            "accept" | "dismiss" => CallbackKind::Dialog,
            name if ROUTE_METHODS.contains(&name) => CallbackKind::Route,
            _ => return,
        };
        if self.expr_tracks_handle(&member.object) {
            self.kind = if self.kind <= CallbackKind::Awaited || self.kind == event {
                event
            } else {
                CallbackKind::ImmediateOp
            };
        }
    }

    fn callee_may_navigate(&self, call: &CallExpression<'_>, may_be_async: bool) -> bool {
        let callee = call.callee.get_inner_expression();
        let Expression::StaticMemberExpression(member) = callee else {
            return may_be_async && self.expr_tracks_handle(callee);
        };
        let name = member.property.name.as_str();
        let constructed = self.expr_is_constructed(&member.object);
        self.expr_tracks_handle(&member.object)
            && (matches!(name, "goto" | "reload")
                || (may_be_async && !is_safe_callback_method(name, constructed)))
    }

    fn callee_is_immediate_op(&self, call: &CallExpression<'_>) -> bool {
        let callee = call.callee.get_inner_expression();
        let Expression::StaticMemberExpression(member) = callee else {
            return self.expr_tracks_handle(callee);
        };
        let name = member.property.name.as_str();
        let constructed = self.expr_is_constructed(&member.object);
        self.expr_tracks_handle(&member.object)
            && !is_safe_callback_method(name, constructed)
            && (constructed
                || !methods::is_sync_value_method(name)
                || !self.value_receiver(&member.object))
    }
}

impl<'ast> Visit<'ast> for CallbackParamFinder<'_, 'ast> {
    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'ast>) {
        if let Some(init) = &decl.init {
            if self.expr_tracks_handle(init) {
                self.track_symbols(init, collect_binding_symbols(&decl.id, self.semantic));
            }
        }
        walk::walk_variable_declarator(self, decl);
    }

    fn visit_assignment_expression(&mut self, assign: &AssignmentExpression<'ast>) {
        if self.expr_tracks_handle(&assign.right) {
            self.track_symbols(
                &assign.right,
                collect_assignment_symbols(&assign.left, self.semantic),
            );
        }
        walk::walk_assignment_expression(self, assign);
    }

    fn visit_for_of_statement(&mut self, stmt: &ForOfStatement<'ast>) {
        if self.expr_tracks_handle(&stmt.right) {
            self.track_symbols(
                &stmt.right,
                collect_for_of_head_symbols(&stmt.left, self.semantic),
            );
        }
        walk::walk_for_of_statement(self, stmt);
    }

    fn visit_await_expression(&mut self, expr: &AwaitExpression<'ast>) {
        self.await_depth += 1;
        walk::walk_await_expression(self, expr);
        self.await_depth -= 1;
    }

    fn visit_tagged_template_expression(
        &mut self,
        tagged: &oxc_ast::ast::TaggedTemplateExpression<'ast>,
    ) {
        if self.expr_tracks_handle(&tagged.tag)
            || tagged
                .quasi
                .expressions
                .iter()
                .any(|arg| self.expr_tracks_handle(arg))
        {
            self.kind = CallbackKind::ImmediateOp;
        }
        walk::walk_tagged_template_expression(self, tagged);
    }

    fn visit_new_expression(&mut self, new: &NewExpression<'ast>) {
        // A mapper can replace an event value with a page object. Its methods
        // cannot inherit the event-method exemption from the input collection.
        if self.mapper_depth != 0 && self.args_track_handle(&new.arguments) {
            self.kind = CallbackKind::ImmediateOp;
        }
        walk::walk_new_expression(self, new);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'ast>) {
        // Repeated writes are still storage, even once the receiver is tracked.
        if let Some(receiver) = collections::local_write(call, self.semantic) {
            if !collections::keeps_methods(receiver, self.semantic)
                && self.args_track_handle(&call.arguments)
            {
                self.kind = CallbackKind::ImmediateOp;
            }
            self.track_write(receiver, &call.arguments);
            walk::walk_call_expression(self, call);
            return;
        }
        self.record_event_method(call);
        if self.builtin_may_invoke_user_code(call) {
            self.kind = CallbackKind::ImmediateOp;
        }
        let is_console = console_method(call, self.semantic).is_some();
        let unawaited_async = self.await_depth > 0 || (self.is_async && !is_console);
        let receiver_callback_pending = self.track_receiver_callback_args(call);
        let tracked_non_builtin_arg = self.args_track_handle(&call.arguments)
            && !builtins::is_sync_builtin_call(call, self.semantic);
        if self.callee_may_navigate(call, unawaited_async)
            || (unawaited_async && tracked_non_builtin_arg)
        {
            self.found_unawaited = true;
            self.kind = CallbackKind::ImmediateOp;
        } else if !is_console {
            if self.callee_is_immediate_op(call) || receiver_callback_pending {
                self.kind = CallbackKind::ImmediateOp;
            } else if tracked_non_builtin_arg && !formatter::is_formatter(call, self.semantic) {
                self.kind = self.kind.max(CallbackKind::PendingOp);
            } else if self.callee_may_navigate(call, true) {
                self.kind = self.kind.max(CallbackKind::Awaited);
            }
        }
        let mapper = matches!(call.callee.get_inner_expression(),
            Expression::StaticMemberExpression(member)
                if matches!(member.property.name.as_str(), "map" | "flatMap" | "reduce" | "reduceRight"));
        self.mapper_depth += usize::from(mapper);
        walk::walk_call_expression(self, call);
        self.mapper_depth -= usize::from(mapper);
    }
}
