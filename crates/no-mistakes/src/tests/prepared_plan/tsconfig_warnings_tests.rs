// no-mistakes-disable-file test-correspondence: included end-to-end plan cases for compiler warnings in prepared_plan/tsconfig_warnings.rs
#[test]
fn warn_on_unaccounted_compiler_configuration() {
    use no_mistakes_invocation::RepoPath;
    let source = RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/test-plan/lilac-tsconfig",
    );
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let mut args =
        super::resource_plan_args(&root, RepoPath::resolve_os_path(&root, "tsconfig.json"));
    args.framework = Some(crate::tests::TestFramework::Vitest);
    let plan = super::generate_plan(&args).unwrap();
    assert!(!plan.fallback_triggered);
    assert!(plan.warnings.iter().any(|warning| {
        warning.r#type == "typescript-config-unaccounted" && warning.file == "tsconfig.json"
    }));
    args.changed_file = vec![RepoPath::resolve_os_path(&root, "config.test.ts")];
    let direct = super::generate_plan(&args).unwrap();
    assert!(direct
        .warnings
        .iter()
        .all(|warning| warning.r#type != "typescript-config-unaccounted"));
}

#[test]
fn warn_on_unaccounted_extended_configuration() {
    use no_mistakes_invocation::RepoPath;
    let root = RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/test-plan/lilac-extends",
    );
    let mut args =
        super::resource_plan_args(&root, RepoPath::resolve_os_path(&root, "shared.json"));
    args.framework = Some(crate::tests::TestFramework::Vitest);
    let plan = super::generate_plan(&args).unwrap();
    assert!(plan.warnings.iter().any(|warning| {
        warning.r#type == "typescript-config-unaccounted" && warning.file == "shared.json"
    }));
}
