impl ImportCollector {
    fn bounded_numeric_initializer(&self, init: &Expression<'_>) -> Option<BoundedValue> {
        if !self.collect_per_item_calls {
            return None;
        }
        self.bounded_number(init).map(BoundedValue::Number)
            .or_else(|| self.clamp_cap(init, true).map(BoundedValue::Clamped))
    }
    fn record_bounded_math_writes(&mut self, program: &Program<'_>) {
        if !self.collect_per_item_calls
            || self.bounded_domains.imported_math
            || self.callee_binding_scope("Math").is_some()
        {
            return;
        }
        let mut scanner = MathWriteScanner::default();
        scanner.visit_program(program);
        self.bounded_domains.math_written = scanner.written;
    }
}

#[derive(Default)]
struct MathWriteScanner {
    written: bool,
}

impl<'a> Visit<'a> for MathWriteScanner {
    fn visit_statement(&mut self, statement: &Statement<'a>) {
        if !self.written {
            walk::walk_statement(self, statement);
        }
    }
    fn visit_expression(&mut self, expression: &Expression<'a>) {
        if !self.written {
            walk::walk_expression(self, expression);
        }
    }
    fn visit_ts_type(&mut self, _: &oxc_ast::ast::TSType<'a>) {}
    fn visit_assignment_target(&mut self, target: &AssignmentTarget<'a>) {
        if target_writes_math(target) {
            self.written = true;
            return;
        }
        walk::walk_assignment_target(self, target);
    }
    fn visit_update_expression(&mut self, update: &oxc_ast::ast::UpdateExpression<'a>) {
        if target_writes_math(update.argument.as_assignment_target()) {
            self.written = true;
            return;
        }
        walk::walk_update_expression(self, update);
    }
    fn visit_unary_expression(&mut self, expression: &oxc_ast::ast::UnaryExpression<'a>) {
        if expression.operator == oxc_ast::ast::UnaryOperator::Delete
            && extract_value_flow::write_targets::from_expression(&expression.argument)
                .is_some_and(|(name, _, _)| write_root(&name) == "Math")
        {
            self.written = true;
            return;
        }
        walk::walk_unary_expression(self, expression);
    }
    fn visit_function(&mut self, function: &Function<'a>, _: oxc_syntax::scope::ScopeFlags) {
        if function.id.as_ref().is_some_and(|id| id.name == "Math")
            || params_bind_math(&function.params)
        {
            return;
        }
        walk::walk_formal_parameters(self, &function.params);
        if let Some(body) = &function.body {
            if !statements_bind_math(&body.statements, true) {
                walk::walk_function_body(self, body);
            }
        }
    }
    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        if params_bind_math(&arrow.params) {
            return;
        }
        walk::walk_formal_parameters(self, &arrow.params);
        if let Some(body) = crate::ast::arrow_function_body(&arrow.body) {
            if !statements_bind_math(&body.statements, true) {
                walk::walk_function_body(self, body);
            }
        } else if let Some(expression) = arrow.body.as_expression() {
            self.visit_expression(expression);
        }
    }
    fn visit_block_statement(&mut self, block: &BlockStatement<'a>) {
        if !statements_bind_math(&block.body, false) {
            walk::walk_block_statement(self, block);
        }
    }
    fn visit_catch_clause(&mut self, clause: &CatchClause<'a>) {
        if clause
            .param
            .as_ref()
            .is_none_or(|param| !pattern_binds_math(&param.pattern))
        {
            walk::walk_catch_clause(self, clause);
        }
    }
    fn visit_for_statement(&mut self, statement: &oxc_ast::ast::ForStatement<'a>) {
        if !matches!(
            &statement.init,
            Some(oxc_ast::ast::ForStatementInit::VariableDeclaration(decl))
                if variable_decl_binds_math(decl)
        ) {
            walk::walk_for_statement(self, statement);
        }
    }
    fn visit_for_in_statement(&mut self, statement: &oxc_ast::ast::ForInStatement<'a>) {
        if !for_left_binds_math(&statement.left) {
            walk::walk_for_in_statement(self, statement);
        }
    }
    fn visit_for_of_statement(&mut self, statement: &oxc_ast::ast::ForOfStatement<'a>) {
        if !for_left_binds_math(&statement.left) {
            walk::walk_for_of_statement(self, statement);
        }
    }
    fn visit_switch_statement(&mut self, statement: &oxc_ast::ast::SwitchStatement<'a>) {
        self.visit_expression(&statement.discriminant);
        if !statement
            .cases
            .iter()
            .any(|case| statements_bind_math(&case.consequent, false))
        {
            for case in &statement.cases {
                self.visit_switch_case(case);
            }
        }
    }
    fn visit_class(&mut self, class: &Class<'a>) {
        if class.id.as_ref().is_some_and(|id| id.name == "Math") {
            self.visit_decorators(&class.decorators);
            return;
        }
        walk::walk_class(self, class);
    }
    fn visit_static_block(&mut self, block: &StaticBlock<'a>) {
        if !statements_bind_math(&block.body, true) {
            walk::walk_static_block(self, block);
        }
    }
    fn visit_ts_module_block(&mut self, block: &TSModuleBlock<'a>) {
        if !statements_bind_math(&block.body, true) {
            walk::walk_ts_module_block(self, block);
        }
    }
}

fn write_root(name: &str) -> &str {
    name.split_once('.').map_or(name, |(root, _)| root)
}

fn target_writes_math(target: &AssignmentTarget<'_>) -> bool {
    extract_value_flow::write_targets::targets(target)
        .iter()
        .any(|(name, _, _)| write_root(name) == "Math")
}

fn pattern_binds_math(pattern: &BindingPattern<'_>) -> bool {
    binding_names(pattern).iter().any(|name| name == "Math")
}

fn params_bind_math(params: &FormalParameters<'_>) -> bool {
    params
        .items
        .iter()
        .any(|param| pattern_binds_math(&param.pattern))
        || params
            .rest
            .as_ref()
            .is_some_and(|rest| pattern_binds_math(&rest.rest.argument))
}

fn variable_decl_binds_math(declaration: &VariableDeclaration<'_>) -> bool {
    declaration
        .declarations
        .iter()
        .any(|declarator| pattern_binds_math(&declarator.id))
}

fn for_left_binds_math(left: &ForStatementLeft<'_>) -> bool {
    matches!(
        left,
        ForStatementLeft::VariableDeclaration(decl) if variable_decl_binds_math(decl)
    )
}

fn statements_bind_math(statements: &[Statement<'_>], include_hoisted_vars: bool) -> bool {
    statements.iter().any(|statement| {
        statement_value_names(statement)
            .iter()
            .any(|name| name == "Math")
    }) || (include_hoisted_vars && has_hoisted_var_binding(statements, "Math"))
}
