use super::const_scope::unwrap_call_start;
use super::imports::TsDynamoImports;
use super::literals::StaticExpr;
use super::scope::CommandVarEntry;
use crate::facts::DynamoOpKind;
use oxc_ast::ast::{
    ArrowFunctionExpression, AssignmentExpression, BlockStatement, BreakStatement, CallExpression,
    ContinueStatement, ForInStatement, ForOfStatement, FunctionBody, IfStatement, LabeledStatement,
    ReturnStatement, SwitchStatement, ThrowStatement, TryStatement, UnaryExpression, UnaryOperator,
    VariableDeclaration, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::Span;
use oxc_syntax::scope::ScopeFlags;
use rustc_hash::FxHashMap;

pub(super) struct TsCollector<'a> {
    pub(super) rel_path: &'a str,
    pub(super) source: &'a str,
    pub(super) imports: TsDynamoImports,
    pub(super) local_clients: super::local_clients::LocalClientIndex,
    pub(super) consts: FxHashMap<String, StaticExpr>,
    pub(super) const_shadow_scopes: Vec<FxHashMap<String, Option<StaticExpr>>>,
    pub(super) in_for_left: bool,
    pub(super) in_var_decl: bool,
    pub(super) fn_scope_depths: Vec<(usize, usize, usize)>,
    pub(super) command_var_scopes: Vec<FxHashMap<String, CommandVarEntry>>,
    pub(super) client_var_scopes: Vec<FxHashMap<String, super::local_clients::ClientSlot>>,
    pub(super) local_paginator_scopes: Vec<FxHashMap<String, super::LocalPaginatorEntry>>,
    pub(super) loop_depth: usize,
    pub(super) flow: crate::flow_index::FlowIndex,
    pub(super) for_await_paginator: bool,
    pub(super) direct_return_call_start: Option<u32>,
    pub(super) immediate_callee_start: Option<u32>,
    pub(super) reachable: bool,
    pub(super) return_exit_frames: Vec<super::exit_frames::ExitFrame>,
    pub(super) throw_exit_frames: Vec<super::exit_frames::ExitFrame>,
    pub(super) break_exit_frames: Vec<super::exit_frames::BreakExitFrame>,
    pub(super) finalizer_jump_gates: Vec<super::exit_frames::FinalizerJumpGate>,
    pub(super) pending_label: Option<String>,
    pub(super) scope_stack: Vec<Span>,
    pub(super) wrapper_ops: FxHashMap<String, DynamoOpKind>,
    pub(super) current_fn: Option<(String, u32)>,
    pub(super) judged: super::wrapper_calls::Judged,
    pub(super) current_class: Option<(u32, bool)>,
    pub(super) operations: super::operations::Operations,
    pub(super) factory_pairs: Vec<super::factories::Pair>,
    pub(super) unresolved_send_lines: Vec<usize>,
}

impl<'a> Visit<'a> for TsCollector<'a> {
    fn visit_function(&mut self, func: &oxc_ast::ast::Function<'a>, flags: ScopeFlags) {
        let prev = self.current_fn.clone();
        if let Some(id) = &func.id {
            self.current_fn = Some(self.function_name(id));
        }
        let propagate = self.immediate_callee_start.take() == Some(func.span.start);
        self.with_function_scope(func.id.is_some(), &func.params, propagate, |this| {
            walk::walk_function(this, func, flags);
        });
        self.current_fn = prev;
    }

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        let prev = self.direct_return_call_start;
        if let Some(expr) = arrow.body.as_expression() {
            self.direct_return_call_start = unwrap_call_start(expr);
        }
        let propagate = self.immediate_callee_start.take() == Some(arrow.span.start);
        self.with_function_scope(false, &arrow.params, propagate, |this| {
            walk::walk_arrow_function_expression(this, arrow);
        });
        self.direct_return_call_start = prev;
    }

    fn visit_return_statement(&mut self, stmt: &ReturnStatement<'a>) {
        let prev = self.direct_return_call_start;
        self.direct_return_call_start = stmt.argument.as_ref().and_then(unwrap_call_start);
        walk::walk_return_statement(self, stmt);
        self.direct_return_call_start = prev;
        if self.reachable {
            self.record_iife_return_exit();
            self.reachable = false;
        }
    }

    fn visit_throw_statement(&mut self, stmt: &ThrowStatement<'a>) {
        walk::walk_throw_statement(self, stmt);
        if self.reachable {
            self.record_throw_exit();
            self.reachable = false;
        }
    }

    fn visit_break_statement(&mut self, stmt: &BreakStatement<'a>) {
        if self.reachable {
            self.record_break_exit(stmt.label.as_ref().map(|l| l.name.as_str()));
            self.reachable = false;
        }
    }

    fn visit_continue_statement(&mut self, stmt: &ContinueStatement<'a>) {
        if self.reachable {
            self.record_continue_exit(stmt.label.as_ref().map(|l| l.name.as_str()));
            self.reachable = false;
        }
    }

    fn visit_class(&mut self, c: &oxc_ast::ast::Class<'a>) {
        self.walk_class_ctx(c);
    }
    fn visit_method_definition(&mut self, m: &oxc_ast::ast::MethodDefinition<'a>) {
        self.walk_method_ctx(m);
    }
    fn visit_property_definition(&mut self, p: &oxc_ast::ast::PropertyDefinition<'a>) {
        self.walk_prop_ctx(p);
    }
    fn visit_static_block(&mut self, b: &oxc_ast::ast::StaticBlock<'a>) {
        self.walk_static_block_ctx(b);
    }
    fn visit_switch_statement(&mut self, stmt: &SwitchStatement<'a>) {
        self.walk_switch_statement(stmt);
    }
    fn visit_try_statement(&mut self, stmt: &TryStatement<'a>) {
        self.walk_try_statement(stmt);
    }
    fn visit_block_statement(&mut self, stmt: &BlockStatement<'a>) {
        self.walk_block_stmt(stmt);
    }
    fn visit_function_body(&mut self, body: &FunctionBody<'a>) {
        self.walk_fn_body(body);
    }
    fn visit_if_statement(&mut self, stmt: &IfStatement<'a>) {
        self.walk_if_branches(stmt);
    }
    fn visit_logical_expression(&mut self, expr: &oxc_ast::ast::LogicalExpression<'a>) {
        self.walk_logical_expr(expr);
    }
    fn visit_conditional_expression(&mut self, expr: &oxc_ast::ast::ConditionalExpression<'a>) {
        self.walk_conditional_expr(expr);
    }
    fn visit_labeled_statement(&mut self, stmt: &LabeledStatement<'a>) {
        let prev = self
            .pending_label
            .replace(stmt.label.name.as_str().to_owned());
        walk::walk_labeled_statement(self, stmt);
        self.pending_label = prev;
    }

    fn visit_assignment_expression(&mut self, assign: &AssignmentExpression<'a>) {
        walk::walk_assignment_expression(self, assign);
        self.record_assignment_binding(assign);
    }

    fn visit_unary_expression(&mut self, expr: &UnaryExpression<'a>) {
        if expr.operator == UnaryOperator::Delete {
            self.invalidate_delete_expr(&expr.argument);
        }
        walk::walk_unary_expression(self, expr);
    }

    fn visit_variable_declaration(&mut self, decl: &VariableDeclaration<'a>) {
        let prev = self.in_var_decl;
        self.in_var_decl = decl.kind.is_var();
        walk::walk_variable_declaration(self, decl);
        self.in_var_decl = prev;
    }

    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'a>) {
        self.walk_variable_declarator(decl);
    }

    fn visit_for_of_statement(&mut self, stmt: &ForOfStatement<'a>) {
        self.walk_for_of_statement(stmt);
    }
    fn visit_for_in_statement(&mut self, stmt: &ForInStatement<'a>) {
        self.walk_for_collection(stmt.span, &stmt.left, &stmt.right, &stmt.body);
    }
    fn visit_while_statement(&mut self, stmt: &oxc_ast::ast::WhileStatement<'a>) {
        let always_true = super::branch_flow::is_unconditional_test(Some(&stmt.test));
        self.with_loop_scope(stmt.span, always_true, |this| {
            walk::walk_while_statement(this, stmt);
        });
    }
    fn visit_do_while_statement(&mut self, stmt: &oxc_ast::ast::DoWhileStatement<'a>) {
        // Only breaks and the post-body test can exit. There is no zero-trip path.
        self.with_loop_scope(stmt.span, true, |this| this.walk_do_iteration(stmt));
    }
    fn visit_for_statement(&mut self, stmt: &oxc_ast::ast::ForStatement<'a>) {
        self.walk_c_style_for(stmt);
    }
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if !self.handle_call(call) {
            let prev = self.immediate_callee_start;
            self.immediate_callee_start = super::member_mut::sync_iife_start(&call.callee);
            walk::walk_call_expression(self, call);
            self.immediate_callee_start = prev;
        }
    }
}
