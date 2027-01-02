fn merge_fixtures(
    mut base: Vec<(String, PlaywrightFixtureKind)>,
    extra: Vec<(String, PlaywrightFixtureKind)>,
) -> Vec<(String, PlaywrightFixtureKind)> {
    for (name, kind) in extra {
        if let Some(existing) = base.iter_mut().find(|(n, _)| *n == name) {
            existing.1 = kind;
        } else {
            base.push((name, kind));
        }
    }
    base
}

fn extract_local_extend_fixtures_from_call(
    call: &CallExpression<'_>,
    bindings: &RouterBindings<'_>,
) -> Vec<(String, PlaywrightFixtureKind)> {
    let Some(member) = call.callee.as_member_expression() else {
        return Vec::new();
    };
    if no_mistakes_ts_facts::ast::member_property_name(member).as_deref() != Some("extend") {
        return Vec::new();
    }
    let base = playwright_test_fixtures_for_expr(member.object(), bindings);
    let extra = extract_extend_fixtures_with(call, &bindings.playwright_type_aliases, &|ty| {
        playwright_ts_type_kind(ty, bindings)
    });
    merge_fixtures(base, extra)
}

fn playwright_test_fixtures_for_expr(
    expr: &Expression<'_>,
    bindings: &RouterBindings<'_>,
) -> Vec<(String, PlaywrightFixtureKind)> {
    let inner = no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(expr);
    if let Expression::Identifier(id) = inner {
        return bindings
            .playwright_local_fixtures
            .get(id.name.as_str())
            .cloned()
            .unwrap_or_default();
    }
    if let Expression::CallExpression(call) = inner {
        return extract_local_extend_fixtures_from_call(call, bindings);
    }
    if let Some(member) = inner.as_member_expression() {
        if matches!(
            no_mistakes_ts_facts::ast::member_property_name(member).as_deref(),
            Some(
                "only"
                    | "skip"
                    | "fixme"
                    | "fail"
                    | "slow"
                    | "beforeAll"
                    | "beforeEach"
                    | "afterAll"
                    | "afterEach"
            )
        ) {
            return playwright_test_fixtures_for_expr(member.object(), bindings);
        }
    }
    Vec::new()
}
