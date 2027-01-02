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

fn extract_local_extend_fixtures(
    expr: &Expression<'_>,
    bindings: &RouterBindings<'_>,
) -> Vec<(String, PlaywrightFixtureKind)> {
    let Expression::CallExpression(call) =
        no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(expr)
    else {
        return Vec::new();
    };
    let Some(member) = call.callee.as_member_expression() else {
        return Vec::new();
    };
    if no_mistakes_ts_facts::ast::member_property_name(member).as_deref() != Some("extend") {
        return Vec::new();
    }
    let mut base = extract_local_extend_fixtures(member.object(), bindings);
    if base.is_empty() {
        if let Expression::Identifier(id) =
            no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(member.object())
        {
            if let Some(existing) = bindings.playwright_local_fixtures.get(id.name.as_str()) {
                base.extend(existing.iter().cloned());
            }
        }
    }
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
    if let Expression::CallExpression(_) = inner {
        return extract_local_extend_fixtures(inner, bindings);
    }
    if let Some(member) = inner.as_member_expression() {
        if matches!(
            no_mistakes_ts_facts::ast::member_property_name(member).as_deref(),
            Some("only" | "skip" | "fixme" | "fail" | "slow")
        ) {
            return playwright_test_fixtures_for_expr(member.object(), bindings);
        }
    }
    Vec::new()
}
