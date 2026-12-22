use super::body::{summarize_function, BodySource, BodyWalker};
use super::body_expr::{walk_expr, walk_test_expr};
use super::collect::summarize_expr_helper;
use super::sql_literal::{decl_start, static_sql_literal};
use oxc_ast::ast::{
    BindingPattern, ForStatementInit, Statement, VariableDeclaration, VariableDeclarationKind,
};

impl<'a> BodyWalker<'a, '_> {
    pub(super) fn walk_statements(&mut self, stmts: &'a [Statement<'a>]) {
        for stmt in stmts {
            if let Statement::FunctionDeclaration(func) = stmt {
                if !func.generator {
                    if let (Some(id), Some(body)) = (func.id.as_ref(), func.body.as_ref()) {
                        let start = decl_start(func);
                        let nested = summarize_function(
                            self.ctx,
                            &func.params,
                            BodySource::Block(&body.statements),
                            self.out,
                        );
                        self.out.scoped.insert(start, nested);
                        if let Some(fns) = self.local_fns.last_mut() {
                            fns.insert(id.name.to_string(), start);
                        }
                    }
                }
            }
        }
        for stmt in stmts {
            self.walk_statement(stmt);
        }
    }

    pub(super) fn walk_statement(&mut self, stmt: &'a Statement<'a>) {
        match stmt {
            Statement::BlockStatement(block) => self.walk_block_scoped(&block.body),
            Statement::ExpressionStatement(expr) => walk_expr(self, &expr.expression),
            Statement::ReturnStatement(ret) => {
                if let Some(arg) = &ret.argument {
                    walk_expr(self, arg);
                }
            }
            Statement::ThrowStatement(throw) => walk_expr(self, &throw.argument),
            Statement::VariableDeclaration(decl) => self.walk_var_decl(decl),
            Statement::IfStatement(stmt) => {
                walk_test_expr(self, &stmt.test);
                self.walk_statement(&stmt.consequent);
                if let Some(alt) = &stmt.alternate {
                    self.walk_statement(alt);
                }
            }
            Statement::TryStatement(stmt) => {
                self.walk_block_scoped(&stmt.block.body);
                if let Some(handler) = &stmt.handler {
                    self.walk_block_scoped(&handler.body.body);
                }
                if let Some(finalizer) = &stmt.finalizer {
                    self.walk_block_scoped(&finalizer.body);
                }
            }
            Statement::ForStatement(stmt) => {
                self.push_scope();
                if let Some(init) = &stmt.init {
                    match init {
                        ForStatementInit::VariableDeclaration(decl) => self.walk_var_decl(decl),
                        other => {
                            if let Some(expr) = other.as_expression() {
                                walk_expr(self, expr);
                            }
                        }
                    }
                }
                if let Some(test) = &stmt.test {
                    walk_test_expr(self, test);
                }
                if let Some(update) = &stmt.update {
                    walk_expr(self, update);
                }
                self.walk_statement(&stmt.body);
                self.pop_scope();
            }
            Statement::ForOfStatement(stmt) => {
                self.push_scope();
                walk_expr(self, &stmt.right);
                self.walk_statement(&stmt.body);
                self.pop_scope();
            }
            Statement::ForInStatement(stmt) => {
                self.push_scope();
                walk_expr(self, &stmt.right);
                self.walk_statement(&stmt.body);
                self.pop_scope();
            }
            Statement::WhileStatement(stmt) => {
                walk_test_expr(self, &stmt.test);
                self.walk_statement(&stmt.body);
            }
            Statement::DoWhileStatement(stmt) => {
                self.walk_statement(&stmt.body);
                walk_test_expr(self, &stmt.test);
            }
            Statement::SwitchStatement(stmt) => {
                walk_expr(self, &stmt.discriminant);
                for case in &stmt.cases {
                    if let Some(test) = &case.test {
                        walk_expr(self, test);
                    }
                    self.walk_statements(&case.consequent);
                }
            }
            Statement::LabeledStatement(stmt) => self.walk_statement(&stmt.body),
            _ => {}
        }
    }

    pub(super) fn walk_block_scoped(&mut self, stmts: &'a [Statement<'a>]) {
        self.push_scope();
        self.walk_statements(stmts);
        self.pop_scope();
    }

    fn walk_var_decl(&mut self, decl: &'a VariableDeclaration<'a>) {
        let is_const = decl.kind == VariableDeclarationKind::Const;
        for declarator in &decl.declarations {
            if let Some(init) = &declarator.init {
                if self.bind_local_alias(&declarator.id, init, is_const) {
                    continue;
                }
                if is_const {
                    if let BindingPattern::BindingIdentifier(id) = &declarator.id {
                        if let Some(nested) = summarize_expr_helper(self.ctx, init, self.out) {
                            let start = id.span.start;
                            self.out.scoped.insert(start, nested);
                            if let Some(fns) = self.local_fns.last_mut() {
                                fns.insert(id.name.to_string(), start);
                            }
                            continue;
                        }
                        if let Some(sql) =
                            static_sql_literal(init, self.ctx.options, self.ctx.functions)
                        {
                            if let Some(sqls) = self.local_sql.last_mut() {
                                sqls.insert(id.name.to_string(), sql);
                            }
                        }
                    }
                }
                walk_expr(self, init);
            }
            self.record_shadowed_pattern(&declarator.id);
        }
    }
}
