#[test]
fn adjacent_manual_mock_selects_only_consumers_without_an_explicit_factory() {
    let source = no_mistakes::codebase::ts_resolver::normalize_path(
        &no_mistakes_invocation::RepoPath::resolve_os_path(
            Path::new(env!("CARGO_MANIFEST_DIR")),
            "../../fixtures/test-plan/manual-mock-impact",
        ),
    );
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let changed = no_mistakes_invocation::RepoPath::resolve_os_path(&root, "__mocks__/clock.ts");
    use crate::tests::TestFramework;

    for (framework, expected) in [
        (TestFramework::Vitest, "manual-vitest.test.ts"),
        (TestFramework::Jest, "manual-jest.test.ts"),
    ] {
        let mut args = resource_plan_args(&root, changed.clone());
        args.framework = Some(framework);
        let plan = generate_plan(&args).unwrap();
        let selected = plan
            .selected_tests
            .iter()
            .map(|test| test.test_file.as_str())
            .collect::<Vec<_>>();
        assert_eq!(selected, [expected]);
        assert!(!plan.fallback_triggered);
    }
}
