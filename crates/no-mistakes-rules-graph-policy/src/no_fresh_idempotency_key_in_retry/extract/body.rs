//! Statement walker and function declaration extraction.

use super::super::facts::{FileFacts, FnFacts, FnId, LocalBinding, SymId, Target};
use no_mistakes_core::fx::FxHashMap;
use oxc_ast::ast::{
    ArrowFunctionBody, BindingPattern, Declaration, ForStatementInit, FormalParameter, Function,
    Statement, VariableDeclaration, VariableDeclarationKind,
};
use oxc_semantic::Scoping;

pub(super) struct ExtractCtx<'a, 'b> {
    pub(super) facts: &'a mut FileFacts,
    pub(super) scoping: &'a Scoping,
    pub(super) local_aliases: &'b mut FxHashMap<SymId, Target>,
}

impl ExtractCtx<'_, '_> {
    pub(super) fn extract_stmts(
        &mut self,
        fn_id: FnId,
        stmts: &[Statement<'_>],
        conditional: bool,
        in_guard: bool,
        sink: Option<&str>,
    ) {
        for stmt in stmts {
            self.extract_stmt(fn_id, stmt, conditional, in_guard, sink);
        }
    }

    fn extract_stmt(
        &mut self,
        fn_id: FnId,
        stmt: &Statement<'_>,
        conditional: bool,
        in_guard: bool,
        sink: Option<&str>,
    ) {
        match stmt {
            Statement::VariableDeclaration(var) => self.extract_var_decl(fn_id, var),
            Statement::FunctionDeclaration(func) => self.extract_fn_decl(fn_id, func),
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::FunctionDeclaration(func) => self.extract_fn_decl(fn_id, func),
                Declaration::VariableDeclaration(var) => self.extract_var_decl(fn_id, var),
                _ => {}
            },
            Statement::ExportDefaultDeclaration(default) => {
                self.extract_export_default(fn_id, default);
            }
            Statement::ExpressionStatement(expr_stmt) => {
                self.walk_expr(fn_id, &expr_stmt.expression, conditional, in_guard, sink);
            }
            Statement::ReturnStatement(ret) => {
                if let Some(arg) = &ret.argument {
                    let fact = self.expr_fact(fn_id, arg);
                    self.facts.functions[fn_id].returns.push(fact);
                    self.walk_expr(fn_id, arg, conditional, in_guard, sink);
                }
            }
            Statement::BlockStatement(block) => {
                self.extract_stmts(fn_id, &block.body, conditional, in_guard, sink);
            }
            Statement::IfStatement(if_stmt) => {
                self.walk_expr(fn_id, &if_stmt.test, conditional, in_guard, sink);
                let guard = super::walk::is_negated_guard(&if_stmt.test);
                self.extract_stmt(fn_id, &if_stmt.consequent, true, in_guard || guard, sink);
                if let Some(alt) = &if_stmt.alternate {
                    self.extract_stmt(fn_id, alt, true, in_guard, sink);
                }
            }
            Statement::TryStatement(try_stmt) => {
                self.extract_stmts(fn_id, &try_stmt.block.body, conditional, in_guard, sink);
                if let Some(handler) = &try_stmt.handler {
                    self.extract_stmts(fn_id, &handler.body.body, true, in_guard, sink);
                }
                if let Some(finalizer) = &try_stmt.finalizer {
                    self.extract_stmts(fn_id, &finalizer.body, conditional, in_guard, sink);
                }
            }
            Statement::ForStatement(loop_stmt) => {
                if let Some(init) = &loop_stmt.init {
                    match init {
                        ForStatementInit::VariableDeclaration(var) => {
                            self.extract_var_decl(fn_id, var);
                        }
                        _ => {
                            if let Some(expr) = init.as_expression() {
                                self.walk_expr(fn_id, expr, true, in_guard, sink);
                            }
                        }
                    }
                }
                self.extract_stmt(fn_id, &loop_stmt.body, true, in_guard, sink);
            }
            Statement::ForInStatement(s) => self.extract_stmt(fn_id, &s.body, true, in_guard, sink),
            Statement::ForOfStatement(s) => self.extract_stmt(fn_id, &s.body, true, in_guard, sink),
            Statement::WhileStatement(w) => {
                self.walk_expr(fn_id, &w.test, true, in_guard, sink);
                self.extract_stmt(fn_id, &w.body, true, in_guard, sink);
            }
            Statement::DoWhileStatement(d) => {
                self.extract_stmt(fn_id, &d.body, true, in_guard, sink);
            }
            Statement::SwitchStatement(sw) => {
                self.walk_expr(fn_id, &sw.discriminant, conditional, in_guard, sink);
                for case in &sw.cases {
                    self.extract_stmts(fn_id, &case.consequent, true, in_guard, sink);
                }
            }
            Statement::ThrowStatement(throw_stmt) => {
                self.walk_expr(fn_id, &throw_stmt.argument, conditional, in_guard, sink);
            }
            _ => {}
        }
    }

    fn extract_fn_decl(&mut self, parent: FnId, func: &Function<'_>) {
        let name = func.id.as_ref().map(|id| id.name.to_string());
        let child = self.extract_fn_expr(parent, func, name);
        if let Some(id) = &func.id {
            self.facts.functions[parent]
                .locals
                .insert(id.symbol_id().index() as SymId, LocalBinding::Fn(child));
            if parent == 0 {
                self.facts.module_fns.insert(id.name.to_string(), child);
            }
        }
    }

    pub(super) fn extract_fn_expr(
        &mut self,
        parent: FnId,
        func: &Function<'_>,
        name: Option<String>,
    ) -> FnId {
        let label = name.or_else(|| func.id.as_ref().map(|id| id.name.to_string()));
        let child = self.alloc_fn(parent, label, func.span.start as usize, &func.params.items);
        if let Some(body) = &func.body {
            self.extract_stmts(child, &body.statements, false, false, None);
        }
        child
    }

    pub(super) fn extract_arrow(
        &mut self,
        parent: FnId,
        arrow: &oxc_ast::ast::ArrowFunctionExpression<'_>,
        name: Option<String>,
    ) -> FnId {
        let child = self.alloc_fn(parent, name, arrow.span.start as usize, &arrow.params.items);
        match &arrow.body {
            ArrowFunctionBody::FunctionBody(body) => {
                self.extract_stmts(child, &body.statements, false, false, None);
            }
            _ => {
                if let Some(expr) = arrow.body.as_expression() {
                    let fact = self.expr_fact(child, expr);
                    self.facts.functions[child].returns.push(fact);
                    self.walk_expr(child, expr, false, false, None);
                }
            }
        }
        child
    }

    fn alloc_fn(
        &mut self,
        parent: FnId,
        name: Option<String>,
        offset: usize,
        params: &[FormalParameter<'_>],
    ) -> FnId {
        let id = self.facts.functions.len();
        let param_syms = params
            .iter()
            .map(|param| match &param.pattern {
                BindingPattern::BindingIdentifier(ident) => {
                    Some(ident.symbol_id().index() as SymId)
                }
                _ => None,
            })
            .collect();
        self.facts.functions.push(FnFacts {
            parent: Some(parent),
            name,
            line: offset,
            params: param_syms,
            ..FnFacts::default()
        });
        id
    }

    fn extract_var_decl(&mut self, fn_id: FnId, var: &VariableDeclaration<'_>) {
        let is_const = matches!(var.kind, VariableDeclarationKind::Const);
        for decl in &var.declarations {
            self.extract_declarator(fn_id, is_const, decl);
        }
    }
}
