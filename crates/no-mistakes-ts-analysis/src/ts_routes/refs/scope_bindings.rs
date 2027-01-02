fn collect_function_scope_var_bindings<'a>(
    stmts: &[Statement<'a>],
    bindings: &mut RouterBindings<'a>,
) {
    for stmt in stmts {
        match stmt {
            Statement::VariableDeclaration(var_decl)
                if var_decl.kind == VariableDeclarationKind::Var =>
            {
                collect_router_bindings_from_var_decl(var_decl, bindings);
            }
            Statement::BlockStatement(block) => {
                collect_function_scope_var_bindings(&block.body, bindings);
            }
            Statement::IfStatement(if_stmt) => {
                collect_function_scope_var_bindings(
                    std::slice::from_ref(&if_stmt.consequent),
                    bindings,
                );
                if let Some(alt) = &if_stmt.alternate {
                    collect_function_scope_var_bindings(std::slice::from_ref(alt), bindings);
                }
            }
            Statement::ForStatement(for_stmt) => {
                match &for_stmt.init {
                    Some(ForStatementInit::VariableDeclaration(var_decl))
                        if var_decl.kind == VariableDeclarationKind::Var =>
                    {
                        collect_router_bindings_from_var_decl(var_decl, bindings);
                    }
                    _ => {}
                }
                collect_function_scope_var_bindings(std::slice::from_ref(&for_stmt.body), bindings);
            }
            Statement::ForInStatement(for_stmt) => {
                collect_for_statement_left_var_bindings(&for_stmt.left, bindings);
                collect_function_scope_var_bindings(std::slice::from_ref(&for_stmt.body), bindings);
            }
            Statement::ForOfStatement(for_stmt) => {
                collect_for_statement_left_var_bindings(&for_stmt.left, bindings);
                collect_function_scope_var_bindings(std::slice::from_ref(&for_stmt.body), bindings);
            }
            Statement::WhileStatement(while_stmt) => {
                collect_function_scope_var_bindings(
                    std::slice::from_ref(&while_stmt.body),
                    bindings,
                );
            }
            Statement::DoWhileStatement(do_while_stmt) => {
                collect_function_scope_var_bindings(
                    std::slice::from_ref(&do_while_stmt.body),
                    bindings,
                );
            }
            Statement::SwitchStatement(switch_stmt) => {
                for case in &switch_stmt.cases {
                    collect_function_scope_var_bindings(&case.consequent, bindings);
                }
            }
            Statement::TryStatement(try_stmt) => {
                collect_function_scope_var_bindings(&try_stmt.block.body, bindings);
                if let Some(handler) = &try_stmt.handler {
                    collect_function_scope_var_bindings(&handler.body.body, bindings);
                }
                if let Some(finalizer) = &try_stmt.finalizer {
                    collect_function_scope_var_bindings(&finalizer.body, bindings);
                }
            }
            _ => {}
        }
    }
}

fn collect_router_bindings_for_scope<'a>(
    stmts: &[Statement<'a>],
    bindings: &mut RouterBindings<'a>,
) {
    collect_scope_router_bindings(stmts, bindings);
    collect_function_scope_var_bindings(stmts, bindings);
}

fn collect_for_statement_left_var_bindings<'a>(
    left: &ForStatementLeft<'a>,
    bindings: &mut RouterBindings<'a>,
) {
    if let ForStatementLeft::VariableDeclaration(var_decl) = left {
        if var_decl.kind == VariableDeclarationKind::Var {
            collect_router_bindings_from_var_decl(var_decl, bindings);
        }
    }
}

fn collect_router_bindings_from_var_decl<'a>(
    var_decl: &oxc_ast::ast::VariableDeclaration<'a>,
    bindings: &mut RouterBindings<'a>,
) {
    for decl in &var_decl.declarations {
        remove_shadowed_binding(&decl.id, bindings);
        if let Some(init) = decl.init.as_ref() {
            if is_use_router_call(init) {
                add_router_binding_pattern(&decl.id, bindings);
            } else if let Some(origin) = playwright_client(init, bindings) {
                if let BindingPattern::BindingIdentifier(id) = &decl.id {
                    insert_shared_map(&mut bindings.playwright_request, id.name.as_str(), origin);
                }
            } else if let Some(origin) = playwright_test_origin(init, bindings) {
                if let BindingPattern::BindingIdentifier(id) = &decl.id {
                    insert_shared_map(&mut bindings.playwright_tests, id.name.as_str(), origin);
                    let fixtures = playwright_test_fixtures_for_expr(init, bindings);
                    if !fixtures.is_empty() {
                        insert_shared_map(&mut bindings.playwright_local_fixtures, id.name.as_str(), fixtures);
                    }
                }
            }
        }
    }
}

fn playwright_client(
    expr: &Expression<'_>,
    bindings: &RouterBindings<'_>,
) -> Option<RequestClient> {
    let mut inner = no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(expr);
    if let Expression::AwaitExpression(await_expr) = inner {
        inner = no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(&await_expr.argument);
    }
    if let Expression::Identifier(id) = inner {
        return bindings.playwright_request.get(id.name.as_str()).cloned().or_else(|| {
            bindings.playwright_candidate_fixtures.get(id.name.as_str()).map(|(origin, name)| {
                RequestClient { origin: origin.clone(), base: ContextBase::Project, custom_fixture: Some((name.clone(), PlaywrightFixtureKind::Request)) }
            })
        });
    }
    if let Some(member) = inner.as_member_expression() {
        return page_request_client(member, bindings);
    }
    let Expression::CallExpression(call) = inner else {
        return None;
    };
    let member = call.callee.as_member_expression()?;
    if no_mistakes_ts_facts::ast::member_property_name(member).as_deref() != Some("newContext") {
        return None;
    }
    let origin = match no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(member.object()) {
        Expression::Identifier(id) => bindings
            .playwright_request_factory
            .contains(id.name.as_str())
            .then_some(PlaywrightTestOrigin::Playwright),
        obj => obj.as_member_expression().and_then(|req| {
            (no_mistakes_ts_facts::ast::member_property_name(req).as_deref() == Some("request"))
                .then(|| match no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(req.object()) {
                    Expression::Identifier(id) => {
                        bindings.playwright_namespaces.get(id.name.as_str()).cloned()
                    }
                    _ => None,
                })
                .flatten()
        }),
    }?;
    Some(RequestClient { origin, base: context_base(call), custom_fixture: None })
}

fn add_router_binding_pattern<'a>(pattern: &BindingPattern<'a>, bindings: &mut RouterBindings<'a>) {
    match pattern {
        BindingPattern::BindingIdentifier(id) => {
            insert_shared(&mut bindings.objects, id.name.as_str());
        }
        BindingPattern::ObjectPattern(obj) => {
            for prop in &obj.properties {
                let Some(key) = no_mistakes_ts_facts::ast::property_key_name(&prop.key) else {
                    continue;
                };
                if !matches!(key.as_ref(), "push" | "replace" | "prefetch") {
                    continue;
                }
                if let Some(name) = router_method_binding_name(&prop.value) {
                    insert_shared(&mut bindings.methods, name);
                }
            }
        }
        _ => {}
    }
}

fn is_use_router_call(expr: &Expression) -> bool {
    if let Expression::CallExpression(call) = expr {
        match &call.callee {
            Expression::Identifier(id) => id.name.as_str() == "useRouter",
            other => other
                .as_member_expression()
                .and_then(|m| no_mistakes_ts_facts::ast::member_property_name(m))
                .map(|n| n == "useRouter")
                .unwrap_or(false),
        }
    } else {
        false
    }
}
