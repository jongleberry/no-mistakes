use super::imports::TsDynamoImports;
use super::literals::{capture_static_expr, ConstBindings};
use super::scope::CommandVarEntry;
use crate::facts::{DynamoOpKind, DynamoOperationFact};
use oxc_ast::ast::{
    ArrowFunctionExpression, AssignmentExpression, BindingPattern, BlockStatement, CallExpression,
    Expression, ForOfStatement, FunctionBody, ReturnStatement, VariableDeclarator,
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
    pub(super) command_var_scopes: Vec<FxHashMap<String, Option<CommandVarEntry>>>,
    pub(super) local_paginator_scopes: Vec<FxHashMap<String, super::LocalPaginatorEntry>>,
    pub(super) loop_depth: usize,
    pub(super) loop_header: Option<Span>,
    pub(super) for_await_paginator: bool,
    pub(super) direct_return_call_start: Option<u32>,
    pub(super) scope_stack: Vec<Span>,
    pub(super) wrapper_ops: FxHashMap<String, DynamoOpKind>,
    pub(super) current_fn: Option<String>,
    pub(super) operations: Vec<DynamoOperationFact>,
}

fn unwrap_call_start(mut expr: &Expression<'_>) -> Option<u32> {
    for _ in 0..8 {
        match expr {
            Expression::AwaitExpression(a) => expr = &a.argument,
            Expression::ParenthesizedExpression(p) => expr = &p.expression,
            Expression::TSAsExpression(a) => expr = &a.expression,
            Expression::TSSatisfiesExpression(s) => expr = &s.expression,
            Expression::TSNonNullExpression(n) => expr = &n.expression,
            Expression::CallExpression(call) => return Some(call.span.start),
            _ => return None,
        }
    }
    None
}

impl<'a> TsCollector<'a> {
    pub(super) fn with_loop_scope(
        &mut self,
        span: Span,
        header: Option<Span>,
        walk_fn: impl FnOnce(&mut Self),
    ) {
        self.loop_depth += 1;
        let prev_hdr = self.loop_header;
        self.loop_header = header;
        self.scope_stack.push(span);
        walk_fn(self);
        self.scope_stack.pop();
        self.loop_depth -= 1;
        self.loop_header = prev_hdr;
    }
}

impl<'a> Visit<'a> for TsCollector<'a> {
    fn visit_function(&mut self, func: &oxc_ast::ast::Function<'a>, flags: ScopeFlags) {
        let prev = self.current_fn.clone();
        if let Some(id) = &func.id {
            self.current_fn = Some(id.name.as_str().to_owned());
        }
        self.with_function_scope(&func.params, |this| {
            walk::walk_function(this, func, flags);
        });
        self.current_fn = prev;
    }

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        let prev = self.direct_return_call_start;
        if let Some(expr) = arrow.body.as_expression() {
            self.direct_return_call_start = unwrap_call_start(expr);
        }
        self.with_function_scope(&arrow.params, |this| {
            walk::walk_arrow_function_expression(this, arrow);
        });
        self.direct_return_call_start = prev;
    }

    fn visit_return_statement(&mut self, stmt: &ReturnStatement<'a>) {
        let prev = self.direct_return_call_start;
        self.direct_return_call_start = stmt.argument.as_ref().and_then(unwrap_call_start);
        walk::walk_return_statement(self, stmt);
        self.direct_return_call_start = prev;
    }

    fn visit_block_statement(&mut self, stmt: &BlockStatement<'a>) {
        let saved_consts = self.consts.clone();
        self.push_command_scope();
        self.push_paginator_scope();
        walk::walk_block_statement(self, stmt);
        self.pop_paginator_scope();
        self.pop_command_scope();
        self.consts = saved_consts;
    }

    fn visit_function_body(&mut self, body: &FunctionBody<'a>) {
        self.scope_stack.push(body.span);
        self.push_command_scope();
        self.push_paginator_scope();
        walk::walk_function_body(self, body);
        self.pop_paginator_scope();
        self.pop_command_scope();
        self.scope_stack.pop();
    }

    fn visit_assignment_expression(&mut self, assign: &AssignmentExpression<'a>) {
        walk::walk_assignment_expression(self, assign);
        self.record_assignment_binding(assign);
    }

    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'a>) {
        if let BindingPattern::BindingIdentifier(id) = &decl.id {
            let name = id.name.as_str().to_owned();
            let Some(init) = &decl.init else {
                self.bind_command_var(name.clone(), None);
                self.consts
                    .insert(name, super::literals::StaticExpr::Undefined);
                walk::walk_variable_declarator(self, decl);
                return;
            };
            if super::is_client_init(init, &self.imports) {
                self.imports.client_vars.insert(name.clone());
            }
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
            self.consts
                .insert(name.clone(), capture_static_expr(init, &self.consts));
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
            self.bind_command_var(name.to_owned(), None);
            self.consts
                .insert(name.to_owned(), super::literals::StaticExpr::Dynamic);
        }
        walk::walk_variable_declarator(self, decl);
    }

    fn visit_for_of_statement(&mut self, stmt: &ForOfStatement<'a>) {
        let prev_pag = self.for_await_paginator;
        if stmt.r#await && self.visit_for_await_paginator(stmt) {
            self.for_await_paginator = prev_pag;
            return;
        }
        self.with_loop_scope(stmt.span, Some(stmt.right.span()), |this| {
            walk::walk_for_of_statement(this, stmt)
        });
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
        self.with_loop_scope(stmt.span, stmt.test.as_ref().map(|t| t.span()), |this| {
            walk::walk_for_statement(this, stmt)
        });
    }
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if !self.handle_call(call) {
            walk::walk_call_expression(self, call);
        }
    }
}
