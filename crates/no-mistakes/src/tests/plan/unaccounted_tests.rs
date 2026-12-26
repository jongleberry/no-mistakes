// no-mistakes-disable-file test-correspondence: included end-to-end plan cases for environment warnings in plan/unaccounted.rs
#[test]
fn warn_on_unaccounted_environment_inputs() {
    use no_mistakes_invocation::RepoPath;
    let source = RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/test-plan/lilac-runtime",
    );
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let mut args = super::resource_plan_args(&root, RepoPath::resolve_os_path(&root, ".env"));
    args.framework = Some(crate::tests::TestFramework::Vitest);
    let plan = super::generate_plan(&args).unwrap();
    assert!(!plan.fallback_triggered);
    assert!(plan.warnings.iter().any(|warning| {
        warning.r#type == "runner-environment-unaccounted" && warning.file == ".env"
    }));
    args.changed_file = vec![RepoPath::resolve_os_path(&root, "env.test.ts")];
    let direct = super::generate_plan(&args).unwrap();
    assert!(direct
        .warnings
        .iter()
        .all(|warning| warning.r#type != "runner-environment-unaccounted"));
}
