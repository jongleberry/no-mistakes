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
    args.framework = Some(crate::tests::TestFramework::Bun);
    let bun_plan = super::generate_plan(&args).unwrap();
    assert!(bun_plan.warnings.iter().any(|warning| {
        warning.r#type == "runner-environment-unaccounted" && warning.file == ".env"
    }));

    let clean_source = RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/test-plan/lilac-runtime-clean",
    );
    let clean_fixture = crate::test_support::materialize_saved_fixture(&clean_source);
    let clean_root = clean_fixture.path().canonicalize().unwrap();

    // Unaccounted file outside the four recognized root env names.
    let mut other_env = super::resource_plan_args(
        &clean_root,
        RepoPath::resolve_os_path(&clean_root, ".env.example"),
    );
    other_env.framework = Some(crate::tests::TestFramework::Vitest);
    let other_plan = super::generate_plan(&other_env).unwrap();
    assert_eq!(other_plan.unaccounted_changed_files, [".env.example"]);
    assert!(other_plan
        .warnings
        .iter()
        .all(|warning| warning.r#type != "runner-environment-unaccounted"));

    // Fallback enabled suppresses the warning for `.env`.
    let mut fallback =
        super::resource_plan_args(&clean_root, RepoPath::resolve_os_path(&clean_root, ".env"));
    fallback.framework = Some(crate::tests::TestFramework::Vitest);
    fallback.config = Some(RepoPath::resolve_os_path(
        &clean_root,
        ".no-mistakes-fallback.yml",
    ));
    fallback.environment = "ci".into();
    let fallback_plan = super::generate_plan(&fallback).unwrap();
    assert!(fallback_plan.fallback_triggered);
    assert!(fallback_plan
        .warnings
        .iter()
        .all(|warning| warning.r#type != "runner-environment-unaccounted"));

    // Framework other than Vitest/Bun does not emit the warning.
    let mut jest =
        super::resource_plan_args(&clean_root, RepoPath::resolve_os_path(&clean_root, ".env"));
    jest.framework = Some(crate::tests::TestFramework::Jest);
    let jest_plan = super::generate_plan(&jest).unwrap();
    assert_eq!(jest_plan.unaccounted_changed_files, [".env"]);
    assert!(jest_plan
        .warnings
        .iter()
        .all(|warning| warning.r#type != "runner-environment-unaccounted"));
}
