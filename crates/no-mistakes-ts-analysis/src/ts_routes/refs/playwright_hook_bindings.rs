fn register_playwright_hook_assignments_stmt<'a>(
    stmt: &Statement<'a>,
    bindings: &mut RouterBindings<'a>,
) {
    let Statement::ExpressionStatement(expr_stmt) = stmt else {
        return;
    };
    let Expression::CallExpression(call) =
        no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(&expr_stmt.expression)
    else {
        return;
    };
    if !is_playwright_hook_callee(&call.callee, bindings) {
        return;
    }
    let mut found = Vec::new();
    for arg in &call.arguments {
        let Some(expr) = arg
            .as_expression()
            .map(no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers)
        else {
            continue;
        };
        let mut hook_bindings = bindings.clone();
        match expr {
            Expression::ArrowFunctionExpression(arrow) => {
                remove_shadowed_parameters(&arrow.params, &mut hook_bindings);
                bind_playwright_parameters(&arrow.params, true, &mut hook_bindings);
                if let oxc_ast::ast::ArrowFunctionBody::FunctionBody(body) = &arrow.body {
                    scan_hook_stmts(&body.statements, &mut hook_bindings, &mut found);
                }
            }
            Expression::FunctionExpression(func) => {
                remove_shadowed_parameters(&func.params, &mut hook_bindings);
                bind_playwright_parameters(&func.params, true, &mut hook_bindings);
                if let Some(body) = &func.body {
                    scan_hook_stmts(&body.statements, &mut hook_bindings, &mut found);
                }
            }
            _ => {}
        }
    }
    for name in found {
        insert_shared(&mut bindings.playwright_request, name);
    }
}

fn scan_hook_stmts<'a>(
    stmts: &[Statement<'a>],
    bindings: &mut RouterBindings<'a>,
    found: &mut Vec<&'a str>,
) {
    for stmt in stmts {
        match stmt {
            Statement::VariableDeclaration(decl) => {
                collect_router_bindings_from_var_decl(decl, bindings);
            }
            Statement::ExpressionStatement(expr_stmt) => {
                if let Expression::AssignmentExpression(assign) =
                    no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(&expr_stmt.expression)
                {
                    record_hook_assign(assign, bindings, found);
                }
            }
            _ => {}
        }
    }
}

fn record_hook_assign<'a>(
    assign: &AssignmentExpression<'a>,
    bindings: &RouterBindings<'a>,
    found: &mut Vec<&'a str>,
) {
    if assign.operator == oxc_syntax::operator::AssignmentOperator::Assign {
        if let oxc_ast::ast::AssignmentTarget::AssignmentTargetIdentifier(id) = &assign.left {
            if is_playwright_new_context_call(&assign.right, bindings) {
                found.push(id.name.as_str());
            }
        }
    }
}
