use super::const_scope::unwrap_call_start;
use super::imports::TsDynamoImports;
use super::literals::{capture_static_expr, ConstBindings, StaticExpr};
use super::scope::CommandVarEntry;
use crate::facts::{DynamoOpKind, DynamoOperationFact};
use oxc_ast::ast::{
    ArrowFunctionExpression, AssignmentExpression, BindingPattern, BlockStatement, CallExpression,
    Expression, ForInStatement, ForOfStatement, FunctionBody, IfStatement, ReturnStatement,
    UnaryExpression, UnaryOperator, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::{GetSpan, Span};
use oxc_syntax::scope::ScopeFlags;
use rustc_hash::FxHashMap;

pub(super) struct TsCollector<'a> {
    pub(super) rel_path: &'a str,
    pub(super) source: &'a str,
    pub(super) imports: TsDynamoImports,
    pub(super) consts: ConstBindings,
    pub(super) const_shadow_scopes: Vec<FxHashMap<String, Option<StaticExpr>>>,
    pub(super) in_for_left: bool,
    pub(super) command_var_scopes: Vec<FxHashMap<String, Option<CommandVarEntry>>>,
    pub(super) client_var_scopes: Vec<FxHashMap<String, bool>>,
    pub(super) local_paginator_scopes: Vec<FxHashMap<String, super::LocalPaginatorEntry>>,
    pub(super) loop_depth: usize,
    pub(super) loop_header: Option<Span>,
    pub(super) for_await_paginator: bool,
    pub(super) direct_return_call_start: Option<u32>,
    pub(super) immediate_callee_start: Option<u32>,
    pub(super) iife_return_exits: Option<(usize, Vec<super::client_scope::BranchSnapshot>)>,
    pub(super) scope_stack: Vec<Span>,
    pub(super) wrapper_ops: FxHashMap<String, DynamoOpKind>,
    pub(super) current_fn: Option<String>,
    pub(super) operations: Vec<DynamoOperationFact>,
}

impl<'a> Visit<'a> for TsCollector<'a> {
    fn visit_function(&mut self, func: &oxc_ast::ast::Function<'a>, flags: ScopeFlags) {
        let prev = self.current_fn.clone();
        if let Some(id) = &func.id {
            self.current_fn = Some(id.name.as_str().to_owned());
        }
        let propagate = self.immediate_callee_start.take() == Some(func.span.start);
        self.with_function_scope(&func.params, propagate, |this| {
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
        self.with_function_scope(&arrow.params, propagate, |this| {
            walk::walk_arrow_function_expression(this, arrow);
        });
        self.direct_return_call_start = prev;
    }

    fn visit_return_statement(&mut self, stmt: &ReturnStatement<'a>) {
        let prev = self.direct_return_call_start;
        self.direct_return_call_start = stmt.argument.as_ref().and_then(unwrap_call_start);
        walk::walk_return_statement(self, stmt);
        self.direct_return_call_start = prev;
        self.record_iife_return_exit();
    }

    fn visit_block_statement(&mut self, stmt: &BlockStatement<'a>) {
        self.push_const_scope();
        self.push_command_scope();
        self.push_client_scope();
        self.push_paginator_scope();
        walk::walk_block_statement(self, stmt);
        self.pop_paginator_scope();
        self.pop_client_scope();
        self.pop_command_scope();
        self.pop_const_scope();
    }

    fn visit_function_body(&mut self, body: &FunctionBody<'a>) {
        self.scope_stack.push(body.span);
        self.push_command_scope();
        self.push_client_scope();
        self.push_paginator_scope();
        walk::walk_function_body(self, body);
        self.pop_paginator_scope();
        self.pop_client_scope();
        self.pop_command_scope();
        self.scope_stack.pop();
    }

    fn visit_if_statement(&mut self, stmt: &IfStatement<'a>) {
        self.walk_if_branches(stmt);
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

    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'a>) {
        if let BindingPattern::BindingIdentifier(id) = &decl.id {
            let name = id.name.as_str().to_owned();
            let Some(init) = &decl.init else {
                self.bind_client_var(name.clone(), false);
                self.bind_command_var(name.clone(), None);
                let val = if self.in_for_left {
                    StaticExpr::Dynamic
                } else {
                    StaticExpr::Undefined
                };
                self.bind_local_const(name, val);
                walk::walk_variable_declarator(self, decl);
                return;
            };
            let is_client = super::is_client_init(init, &self.imports)
                || matches!(init, Expression::Identifier(rhs) if self.lookup_client_var(rhs.name.as_str()));
            self.bind_client_var(name.clone(), is_client);
            if let Expression::CallExpression(call) = init {
                if let Some(op) = self.match_paginator_call(call) {
                    self.bind_command_var(name.clone(), None);
                    let captured = call
                        .arguments
                        .get(1)
                        .and_then(|a| a.as_expression())
                        .map(|e| capture_static_expr(e, &self.consts));
                    self.insert_local_paginator(name, (op, call.span, captured));
                    return;
                }
            }
            self.record_command_binding(&name, init);
            let captured = capture_static_expr(init, &self.consts);
            self.bind_local_const(name.clone(), captured);
            let prev = self.current_fn.clone();
            if matches!(
                init,
                Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)
            ) {
                self.current_fn = Some(name);
            }
            walk::walk_variable_declarator(self, decl);
            self.current_fn = prev;
            return;
        }
        for id in decl.id.get_binding_identifiers() {
            let name = id.name.as_str();
            self.bind_client_var(name.to_owned(), false);
            self.bind_command_var(name.to_owned(), None);
            self.bind_local_const(name.to_owned(), StaticExpr::Dynamic);
        }
        walk::walk_variable_declarator(self, decl);
    }

    fn visit_for_of_statement(&mut self, stmt: &ForOfStatement<'a>) {
        let prev_pag = self.for_await_paginator;
        if stmt.r#await && self.visit_for_await_paginator(stmt) {
            self.for_await_paginator = prev_pag;
            return;
        }
        self.walk_for_collection(stmt.span, &stmt.left, &stmt.right, &stmt.body);
    }

    fn visit_for_in_statement(&mut self, stmt: &ForInStatement<'a>) {
        self.walk_for_collection(stmt.span, &stmt.left, &stmt.right, &stmt.body);
    }

    fn visit_while_statement(&mut self, stmt: &oxc_ast::ast::WhileStatement<'a>) {
        self.with_loop_scope(stmt.span, Some(stmt.test.span()), |this| {
            walk::walk_while_statement(this, stmt)
        });
    }
    fn visit_do_while_statement(&mut self, stmt: &oxc_ast::ast::DoWhileStatement<'a>) {
        self.with_loop_scope(stmt.span, Some(stmt.test.span()), |this| {
            walk::walk_do_while_statement(this, stmt)
        });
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
