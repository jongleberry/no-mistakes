impl<'a> Visit<'a> for CjsIncompleteVisitor {
    fn visit_assignment_expression(&mut self, assign: &AssignmentExpression<'a>) {
        if self.incomplete {
            return;
        }
        let (exports, module) = self.current();
        let sh = ShadowedCjs { exports, module, require: false };
        if targets_active_cjs(&assign.left, &sh, false) && !is_esmodule_target(&assign.left, &sh) {
            self.incomplete = true;
            return;
        }
        walk::walk_assignment_expression(self, assign);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if self.incomplete {
            return;
        }
        let (exports, module) = self.current();
        let sh = ShadowedCjs { exports, module, require: false };
        if is_incomplete_cjs_call(call, &sh, false) {
            self.incomplete = true;
            return;
        }
        walk::walk_call_expression(self, call);
    }

    fn visit_function(&mut self, func: &Function<'a>, flags: oxc_syntax::scope::ScopeFlags) {
        self.with_shadow_frame(|this| {
            if let Some(id) = &func.id {
                this.record_name(id.name.as_str());
            }
            for param in &func.params.items {
                this.record_pat(&param.pattern);
            }
            if let Some(rest) = &func.params.rest {
                this.record_pat(&rest.rest.argument);
            }
            if let Some(body) = &func.body {
                this.record_var_decls(&body.statements);
                this.record_block_decls(&body.statements);
            }
            walk::walk_function(this, func, flags);
        });
    }

    fn visit_arrow_function_expression(&mut self, func: &ArrowFunctionExpression<'a>) {
        self.with_shadow_frame(|this| {
            for param in &func.params.items {
                this.record_pat(&param.pattern);
            }
            if let Some(rest) = &func.params.rest {
                this.record_pat(&rest.rest.argument);
            }
            if let oxc_ast::ast::ArrowFunctionBody::FunctionBody(body) = &func.body {
                this.record_var_decls(&body.statements);
                this.record_block_decls(&body.statements);
            }
            walk::walk_arrow_function_expression(this, func);
        });
    }

    fn visit_block_statement(&mut self, block: &BlockStatement<'a>) {
        self.with_shadow_frame(|this| {
            this.record_block_decls(&block.body);
            walk::walk_block_statement(this, block);
        });
    }

    fn visit_catch_clause(&mut self, clause: &CatchClause<'a>) {
        self.with_shadow_frame(|this| {
            if let Some(param) = &clause.param {
                this.record_pat(&param.pattern);
            }
            walk::walk_catch_clause(this, clause);
        });
    }

    fn visit_for_statement(&mut self, stmt: &ForStatement<'a>) {
        self.with_shadow_frame(|this| {
            if let Some(oxc_ast::ast::ForStatementInit::VariableDeclaration(v)) = &stmt.init {
                if v.kind != VariableDeclarationKind::Var {
                    for d in &v.declarations {
                        this.record_pat(&d.id);
                    }
                }
            }
            walk::walk_for_statement(this, stmt);
        });
    }

    fn visit_for_in_statement(&mut self, stmt: &ForInStatement<'a>) {
        self.with_shadow_frame(|this| {
            if let oxc_ast::ast::ForStatementLeft::VariableDeclaration(v) = &stmt.left {
                if v.kind != VariableDeclarationKind::Var {
                    for d in &v.declarations {
                        this.record_pat(&d.id);
                    }
                }
            }
            walk::walk_for_in_statement(this, stmt);
        });
    }

    fn visit_for_of_statement(&mut self, stmt: &ForOfStatement<'a>) {
        self.with_shadow_frame(|this| {
            if let oxc_ast::ast::ForStatementLeft::VariableDeclaration(v) = &stmt.left {
                if v.kind != VariableDeclarationKind::Var {
                    for d in &v.declarations {
                        this.record_pat(&d.id);
                    }
                }
            }
            walk::walk_for_of_statement(this, stmt);
        });
    }
}

fn is_esmodule_target(left: &AssignmentTarget<'_>, sh: &ShadowedCjs) -> bool {
    match left.as_simple_assignment_target() {
        Some(SimpleAssignmentTarget::StaticMemberExpression(member)) => {
            member.property.name == "__esModule" && is_active_cjs_root_expr(&member.object, sh, false)
        }
        Some(SimpleAssignmentTarget::ComputedMemberExpression(member)) => {
            static_string_expr(&member.expression).as_deref() == Some("__esModule")
                && is_active_cjs_root_expr(&member.object, sh, false)
        }
        _ => false,
    }
}
