fn collect_playwright_import_bindings<'a>(
    import: &oxc_ast::ast::ImportDeclaration<'a>,
    bindings: &mut RouterBindings<'a>,
) {
    let is_value_import = import.import_kind == oxc_ast::ast::ImportOrExportKind::Value;
    for specifier in import.specifiers.iter().flatten() {
        match specifier {
            ImportDeclarationSpecifier::ImportSpecifier(spec) => {
                let is_value =
                    is_value_import && spec.import_kind == oxc_ast::ast::ImportOrExportKind::Value;
                let local = spec.local.name.as_str();
                match no_mistakes_ts_facts::ast::module_export_name(&spec.imported).as_ref() {
                    "test" if is_value => insert_shared(&mut bindings.playwright_tests, local),
                    "request" if is_value => {
                        insert_shared(&mut bindings.playwright_request_factory, local);
                    }
                    "APIRequestContext" => {
                        insert_shared(&mut bindings.playwright_request_types, local);
                    }
                    "Page" | "BrowserContext" => {
                        insert_shared(&mut bindings.playwright_page_types, local);
                    }
                    "Playwright" => insert_shared(&mut bindings.playwright_ns_types, local),
                    _ => {}
                }
            }
            ImportDeclarationSpecifier::ImportNamespaceSpecifier(spec) => {
                insert_pw_namespace(spec.local.name.as_str(), is_value_import, bindings);
            }
            ImportDeclarationSpecifier::ImportDefaultSpecifier(spec) => {
                insert_pw_namespace(spec.local.name.as_str(), is_value_import, bindings);
            }
        }
    }
}

fn insert_pw_namespace<'a>(
    local: &'a str,
    is_value_import: bool,
    bindings: &mut RouterBindings<'a>,
) {
    insert_shared(&mut bindings.playwright_ns_types, local);
    if is_value_import {
        insert_shared(&mut bindings.playwright_namespaces, local);
    }
}

fn is_playwright_test_expr(expr: &Expression<'_>, bindings: &RouterBindings<'_>) -> bool {
    let inner = no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(expr);
    if let Expression::Identifier(id) = inner {
        return bindings.playwright_tests.contains(id.name.as_str());
    }
    inner.as_member_expression().is_some_and(|member| {
        match no_mistakes_ts_facts::ast::member_property_name(member).as_deref() {
            Some("test") => matches!(
                no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(member.object()),
                Expression::Identifier(id) if bindings.playwright_namespaces.contains(id.name.as_str())
            ),
            Some("only" | "skip" | "fixme" | "fail" | "slow") => {
                is_playwright_test_expr(member.object(), bindings)
            }
            _ => false,
        }
    })
}

fn is_playwright_hook_callee(expr: &Expression<'_>, bindings: &RouterBindings<'_>) -> bool {
    let inner = no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(expr);
    inner.as_member_expression().is_some_and(|member| {
        matches!(
            no_mistakes_ts_facts::ast::member_property_name(member).as_deref(),
            Some("beforeAll" | "beforeEach" | "afterAll" | "afterEach")
        ) && is_playwright_test_expr(member.object(), bindings)
    })
}

fn is_playwright_extend_call(expr: &Expression<'_>, bindings: &RouterBindings<'_>) -> bool {
    let Expression::CallExpression(call) =
        no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(expr)
    else {
        return false;
    };
    call.callee.as_member_expression().is_some_and(|member| {
        no_mistakes_ts_facts::ast::member_property_name(member).as_deref() == Some("extend")
            && is_playwright_test_expr(member.object(), bindings)
    })
}

fn callback_span_start(expr: &Expression<'_>) -> Option<u32> {
    match no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(expr) {
        Expression::ArrowFunctionExpression(arrow) => Some(arrow.span.start),
        Expression::FunctionExpression(func) => Some(func.span.start),
        _ => None,
    }
}

fn mark_playwright_fixture_callbacks(
    call: &CallExpression<'_>,
    bindings: &RouterBindings<'_>,
    out: &mut HashSet<u32>,
) {
    if is_playwright_test_expr(&call.callee, bindings)
        || is_playwright_hook_callee(&call.callee, bindings)
    {
        for arg in &call.arguments {
            if let Some(span) = arg.as_expression().and_then(callback_span_start) {
                out.insert(span);
            }
        }
        return;
    }
    let is_extend = call.callee.as_member_expression().is_some_and(|member| {
        no_mistakes_ts_facts::ast::member_property_name(member).as_deref() == Some("extend")
            && is_playwright_test_expr(member.object(), bindings)
    });
    if !is_extend {
        return;
    }
    for arg in &call.arguments {
        let Some(Expression::ObjectExpression(obj)) = arg
            .as_expression()
            .map(no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers)
        else {
            continue;
        };
        for prop in &obj.properties {
            match prop {
                ObjectPropertyKind::ObjectProperty(entry) => {
                    let expr =
                        no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(&entry.value);
                    if let Some(span) = callback_span_start(expr) {
                        out.insert(span);
                    } else if let Expression::ArrayExpression(arr) = expr {
                        if let Some(span) = arr
                            .elements
                            .first()
                            .and_then(|e| e.as_expression())
                            .and_then(callback_span_start)
                        {
                            out.insert(span);
                        }
                    }
                }
                ObjectPropertyKind::MethodProperty(method) => {
                    out.insert(method.value.span.start);
                }
                ObjectPropertyKind::SpreadProperty(_) => {}
            }
        }
    }
}

fn register_playwright_assignment_binding<'a>(
    assign: &AssignmentExpression<'a>,
    bindings: &mut RouterBindings<'a>,
) {
    if assign.operator == oxc_syntax::operator::AssignmentOperator::Assign {
        if let oxc_ast::ast::AssignmentTarget::AssignmentTargetIdentifier(id) = &assign.left {
            if is_playwright_new_context_call(&assign.right, bindings) {
                insert_shared(&mut bindings.playwright_request, id.name.as_str());
            }
        }
    }
}
