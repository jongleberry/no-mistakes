use super::body::{summarize_function, BodySource, BodyWalker};
use super::collect::summarize_expr_helper;
use super::sql_literal::{decl_start, static_sql_literal};
use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, BindingPattern, FormalParameters, Function,
    Statement, VariableDeclaration, VariableDeclarationKind,
};
use oxc_ast_visit::Visit;

impl<'a> BodyWalker<'a, '_> {
    pub(super) fn walk_statements(&mut self, stmts: &[Statement<'a>]) {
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
            self.visit_statement(stmt);
        }
    }

    pub(super) fn walk_block_scoped(&mut self, stmts: &[Statement<'a>]) {
        self.push_scope();
        self.walk_statements(stmts);
        self.pop_scope();
    }

    pub(super) fn walk_function_scoped(&mut self, func: &Function<'a>) {
        self.push_scope();
        self.walk_params_and_shadow(&func.params);
        if let Some(body) = &func.body {
            self.walk_statements(&body.statements);
        }
        self.pop_scope();
    }

    pub(super) fn walk_arrow_scoped(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        self.push_scope();
        self.walk_params_and_shadow(&arrow.params);
        if let Some(expr) = arrow.body.as_expression() {
            self.visit_expression(expr);
        } else if let ArrowFunctionBody::FunctionBody(block) = &arrow.body {
            self.walk_statements(&block.statements);
        }
        self.pop_scope();
    }

    fn walk_params_and_shadow(&mut self, params: &FormalParameters<'a>) {
        for param in &params.items {
            self.visit_formal_parameter(param);
            self.record_shadowed_pattern(&param.pattern);
        }
        if let Some(rest) = &params.rest {
            self.visit_formal_parameter_rest(rest);
            self.record_shadowed_pattern(&rest.rest.argument);
        }
    }

    pub(super) fn walk_var_decl(&mut self, decl: &VariableDeclaration<'a>) {
        let is_const = decl.kind == VariableDeclarationKind::Const;
        for declarator in &decl.declarations {
            if let Some(init) = &declarator.init {
                if self.bind_local_alias(&declarator.id, init, is_const) {
                    self.visit_binding_pattern(&declarator.id);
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
                            self.visit_expression(init);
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
                self.visit_expression(init);
            }
            self.visit_binding_pattern(&declarator.id);
            self.record_shadowed_pattern(&declarator.id);
        }
    }
}
