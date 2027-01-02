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
                    "test" if is_value => insert_shared_map(
                        &mut bindings.playwright_tests,
                        local,
                        PlaywrightTestOrigin::Playwright,
                    ),
                    "mergeTests" if is_value => {
                        insert_shared(&mut bindings.playwright_merge_tests, local);
                    }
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
        insert_shared_map(
            &mut bindings.playwright_namespaces,
            local,
            PlaywrightTestOrigin::Playwright,
        );
    }
}

fn insert_callback_origin(
    out: &mut HashMap<u32, (PlaywrightTestOrigin, Vec<(String, PlaywrightFixtureKind)>)>,
    span: u32, origin: PlaywrightTestOrigin, fixtures: Vec<(String, PlaywrightFixtureKind)>,
) {
    if !matches!(out.get(&span), Some((PlaywrightTestOrigin::Playwright, _))) {
        out.insert(span, (origin, fixtures));
    }
}

fn playwright_test_origin(expr: &Expression<'_>, bindings: &RouterBindings<'_>) -> Option<PlaywrightTestOrigin> {
    let inner = no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(expr);
    if let Expression::Identifier(id) = inner {
        return bindings.playwright_tests.get(id.name.as_str()).cloned();
    }
    if let Expression::CallExpression(call) = inner {
        if let Expression::Identifier(id) = no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(&call.callee) {
            if bindings.playwright_merge_tests.contains(id.name.as_str()) {
                return Some(PlaywrightTestOrigin::Playwright);
            }
        }
        return playwright_extend_origin(inner, bindings);
    }
    let member = inner.as_member_expression()?;
    match no_mistakes_ts_facts::ast::member_property_name(member).as_deref() {
        Some("test") => match no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(member.object()) {
            Expression::Identifier(id) => bindings.playwright_namespaces.get(id.name.as_str()).cloned(),
            _ => None,
        },
        Some("only" | "skip" | "fixme" | "fail" | "slow") => playwright_test_origin(member.object(), bindings),
        _ => None,
    }
}

fn playwright_hook_origin(
    expr: &Expression<'_>,
    bindings: &RouterBindings<'_>,
) -> Option<PlaywrightTestOrigin> {
    let member = no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(expr).as_member_expression()?;
    matches!(
        no_mistakes_ts_facts::ast::member_property_name(member).as_deref(),
        Some("beforeAll" | "beforeEach" | "afterAll" | "afterEach")
    )
    .then(|| playwright_test_origin(member.object(), bindings))
    .flatten()
}

fn playwright_extend_origin(
    expr: &Expression<'_>,
    bindings: &RouterBindings<'_>,
) -> Option<PlaywrightTestOrigin> {
    let Expression::CallExpression(call) =
        no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(expr)
    else {
        return None;
    };
    let member = call.callee.as_member_expression()?;
    (no_mistakes_ts_facts::ast::member_property_name(member).as_deref() == Some("extend"))
        .then(|| playwright_test_origin(member.object(), bindings))
        .flatten()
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
    out: &mut HashMap<u32, (PlaywrightTestOrigin, Vec<(String, PlaywrightFixtureKind)>)>,
) {
    if let Some(origin) = playwright_test_origin(&call.callee, bindings)
        .or_else(|| playwright_hook_origin(&call.callee, bindings))
    {
        let fixtures = playwright_test_fixtures_for_expr(&call.callee, bindings);
        for arg in &call.arguments {
            if let Some(span) = arg.as_expression().and_then(callback_span_start) {
                insert_callback_origin(out, span, origin.clone(), fixtures.clone());
            }
        }
        return;
    }
    let Some(origin) = call.callee.as_member_expression().and_then(|member| {
        (no_mistakes_ts_facts::ast::member_property_name(member).as_deref() == Some("extend"))
            .then(|| playwright_test_origin(member.object(), bindings))
            .flatten()
    }) else {
        return;
    };
    let fixtures = call.callee.as_member_expression().map_or_else(Vec::new, |m| {
        playwright_test_fixtures_for_expr(m.object(), bindings)
    });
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
                        insert_callback_origin(out, span, origin.clone(), fixtures.clone());
                    } else if let Expression::ArrayExpression(arr) = expr {
                        if let Some(span) = arr
                            .elements
                            .first()
                            .and_then(|e| e.as_expression())
                            .and_then(callback_span_start)
                        {
                            insert_callback_origin(out, span, origin.clone(), fixtures.clone());
                        }
                    }
                }
                ObjectPropertyKind::MethodProperty(method) => {
                    insert_callback_origin(out, method.value.span.start, origin.clone(), fixtures.clone());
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
            if let Some(origin) = playwright_client(&assign.right, bindings) {
                insert_shared_map(&mut bindings.playwright_request, id.name.as_str(), origin);
            }
        }
    }
}
