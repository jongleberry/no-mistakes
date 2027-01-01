// no-mistakes-disable-file test-correspondence: included end-to-end plan cases for environment warnings in plan/unaccounted.rs
#[test]
fn warn_on_unaccounted_environment_inputs() {
    use no_mistakes_invocation::RepoPath;
    let source = RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/test-plan/lilac-runtime",
    );
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let mut args = resource_plan_args(&root, RepoPath::resolve_os_path(&root, ".env"));
    args.framework = Some(no_mistakes_core::tests::TestFramework::Vitest);
    let plan = generate_plan(&args).unwrap();
    assert!(!plan.fallback_triggered);
    assert!(plan.warnings.iter().any(|warning| {
        warning.r#type == "runner-environment-unaccounted" && warning.file == ".env"
    }));
    args.framework = Some(no_mistakes_core::tests::TestFramework::Bun);
    let bun_plan = generate_plan(&args).unwrap();
    assert!(bun_plan.warnings.iter().any(|warning| {
        warning.r#type == "runner-environment-unaccounted" && warning.file == ".env"
    }));

    let clean_source = RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/test-plan/lilac-runtime-clean",
    );
    let clean_fixture = no_mistakes_core::test_support::materialize_saved_fixture(&clean_source);
    let clean_root = clean_fixture.path().canonicalize().unwrap();

    // Unaccounted file outside the four recognized root env names.
    let mut other_env = resource_plan_args(
        &clean_root,
        RepoPath::resolve_os_path(&clean_root, ".env.example"),
    );
    other_env.framework = Some(no_mistakes_core::tests::TestFramework::Vitest);
    let other_plan = generate_plan(&other_env).unwrap();
    assert_eq!(other_plan.unaccounted_changed_files, [".env.example"]);
    assert!(other_plan
        .warnings
        .iter()
        .all(|warning| warning.r#type != "runner-environment-unaccounted"));

    // Fallback enabled suppresses the warning for `.env`.
    let mut fallback =
        resource_plan_args(&clean_root, RepoPath::resolve_os_path(&clean_root, ".env"));
    fallback.framework = Some(no_mistakes_core::tests::TestFramework::Vitest);
    fallback.config = Some(RepoPath::resolve_os_path(
        &clean_root,
        ".no-mistakes-fallback.yml",
    ));
    fallback.environment = "ci".into();
    let fallback_plan = generate_plan(&fallback).unwrap();
    assert!(fallback_plan.fallback_triggered);
    assert!(fallback_plan
        .warnings
        .iter()
        .all(|warning| warning.r#type != "runner-environment-unaccounted"));

    // Framework other than Vitest/Bun does not emit the warning.
    let mut jest =
        resource_plan_args(&clean_root, RepoPath::resolve_os_path(&clean_root, ".env"));
    jest.framework = Some(no_mistakes_core::tests::TestFramework::Jest);
    let jest_plan = generate_plan(&jest).unwrap();
    assert_eq!(jest_plan.unaccounted_changed_files, [".env"]);
    assert!(jest_plan
        .warnings
        .iter()
        .all(|warning| warning.r#type != "runner-environment-unaccounted"));
}

#[test]
fn uncovered_inputs_warn_only_for_unowned_changes() {
    use no_mistakes_core::test_support::{git_commit_all, git_init, materialize_saved_fixture};
    use no_mistakes_core::tests::TestFramework;
    let source =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/uncovered-inputs");
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    git_init(&root);
    git_commit_all(&root, "initial script");
    let manifest = root.join("package.json");
    std::fs::copy(root.join("script.json"), &manifest).unwrap();
    let mut args = resource_plan_args(&root, manifest.clone());
    args.base = Some("HEAD".into());
    args.framework = Some(TestFramework::Vitest);
    let inputs = [
        "db/store.prisma",
        "db/migrations/001/migration.sql",
        "package.json",
    ];
    args.changed_file = inputs.iter().map(|file| root.join(file)).collect();
    args.changed_file.push(root.join("db/query.sql"));
    let plan = generate_plan(&args).unwrap();
    assert!(!plan.fallback_triggered);
    assert!(plan.selected_tests.is_empty());
    assert_eq!(plan.warnings.len(), 3, "{:?}", plan.warnings);
    for file in inputs {
        assert!(plan.warnings.iter().any(|warning| {
            warning.r#type == "unaccounted-change"
                && warning.file == file
                && warning.message.contains(file)
                && warning
                    .message
                    .contains("testPlan.vitest.fullSuiteTriggers")
        }));
    }
    args.config = Some(root.join("covered.yml"));
    let covered = generate_plan(&args).unwrap();
    assert!(!covered.fallback_triggered);
    assert!(covered.warnings.is_empty(), "{:?}", covered.warnings);
    assert_eq!(covered.unaccounted_changed_files, ["db/query.sql"]);
    assert_eq!(covered.selected_tests.len(), 1);
    assert_eq!(covered.selected_tests[0].test_file, "storage.test.ts");

    args.config = None;
    args.changed_file = vec![manifest.clone()];
    std::fs::copy(root.join("build.json"), manifest).unwrap();
    let unrelated = generate_plan(&args).unwrap();
    assert_eq!(unrelated.unaccounted_changed_files, ["package.json"]);
    assert!(unrelated.warnings.is_empty(), "{:?}", unrelated.warnings);
}
