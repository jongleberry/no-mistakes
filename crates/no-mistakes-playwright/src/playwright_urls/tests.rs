mod assertions;
mod extract;
mod patterns;

#[test]
fn url_assertion_keeps_the_route_before_a_query() {
    let source =
        include_str!("../../../../test-cases/playwright/query-assertion/specs/view.spec.ts");
    let urls = super::extract_playwright_url_literals_with_helpers(source, &[]);
    assert_eq!(urls, ["/", "/records"]);
}

#[test]
fn step_info_preserves_the_captured_fixture_and_excludes_a_shadowed_page() {
    let source = crate::test_support::fixture_source(&[
        "codebase-analysis",
        "playwright-relative-goto",
        "specs",
        "steps.spec.ts",
    ]);
    let urls = super::extract_playwright_url_literals_with_helpers(&source, &[]);
    assert_eq!(urls, ["./tools", "tools"]);
}

#[test]
fn route_builder_binds_literal_arguments_at_each_call() {
    let source = include_str!("../../../../test-cases/playwright/tern-paths/specs/wing.spec.ts");
    let urls = crate::ast::with_program(
        std::path::Path::new("wing.spec.ts"),
        source,
        |program, source| {
            super::extract_playwright_url_occurrences_from_program(program, source, &[])
        },
    )
    .expect("saved Playwright spec parses");
    let visits = urls
        .iter()
        .map(|item| (item.test_name.as_deref(), item.value.as_str()))
        .collect::<Vec<_>>();
    assert!(visits.contains(&(Some("helper"), "/wing/silver")));
    assert!(visits.contains(&(Some("literal"), "/wing/silver")));
    assert!(visits.contains(&(Some("shadow"), "/other/silver")));
    assert_eq!(visits.len(), 3);
}

#[test]
fn callee_checks_handle_non_member_expressions() {
    let urls = super::extract_playwright_urls("goto('/')");
    assert!(urls.is_empty());
}
