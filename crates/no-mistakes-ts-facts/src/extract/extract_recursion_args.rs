fn stmt_always_exits(stmt: &Statement<'_>) -> bool {
    match stmt {
        Statement::ReturnStatement(_) => true,
        Statement::BlockStatement(block) => block.body.last().is_some_and(stmt_always_exits),
        _ => false,
    }
}

fn collect_reassigned<'a>(
    formals: &FormalParameters<'a>,
    stmts: &[Statement<'a>],
    params: &FxHashMap<String, usize>,
) -> FxHashSet<String> {
    struct Writer<'a> {
        params: &'a FxHashMap<String, usize>,
        out: FxHashSet<String>,
    }
    impl<'a> Visit<'a> for Writer<'_> {
        // OXC visits assignment targets for both assignments and for-in/of heads.
        fn visit_assignment_target(&mut self, target: &oxc_ast::ast::AssignmentTarget<'a>) {
            for (name, _, _) in extract_value_flow::write_targets::targets(target) {
                if self.params.contains_key(name.as_str()) {
                    self.out.insert(name);
                }
            }
            walk::walk_assignment_target(self, target);
        }
        fn visit_update_expression(&mut self, update: &oxc_ast::ast::UpdateExpression<'a>) {
            if let oxc_ast::ast::SimpleAssignmentTarget::AssignmentTargetIdentifier(id) =
                &update.argument
            {
                if self.params.contains_key(id.name.as_str()) {
                    self.out.insert(id.name.to_string());
                }
            }
            walk::walk_update_expression(self, update);
        }
        fn visit_binding_identifier(&mut self, id: &oxc_ast::ast::BindingIdentifier<'a>) {
            if self.params.contains_key(id.name.as_str()) {
                self.out.insert(id.name.to_string());
            }
        }
    }
    let mut writer = Writer {
        params,
        out: fx_set(),
    };
    for param in &formals.items {
        if let Some(init) = &param.initializer {
            writer.visit_expression(init);
        }
        if binding_identifier_name(&param.pattern).is_none() {
            writer.visit_binding_pattern(&param.pattern);
        }
    }
    for stmt in stmts {
        writer.visit_statement(stmt);
    }
    writer.out
}
