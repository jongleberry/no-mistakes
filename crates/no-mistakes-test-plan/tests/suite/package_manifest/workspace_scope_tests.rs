// no-mistakes-disable-file test-correspondence: exercises package manifest handling through tests plan
use no_mistakes_core::tests::{PlanArgs, TestFramework};
use std::path::PathBuf;

fn package_manifest_plan_fixture() -> tempfile::TempDir {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/package-manifest-plan/fixture");
    no_mistakes_core::test_support::materialize_saved_fixture(&source)
}

fn workspace_plan_args(
    framework: Option<TestFramework>,
    root: &std::path::Path,
    fallback: bool,
) -> PlanArgs {
    PlanArgs {
        framework,
        root: root.to_path_buf(),
        base: None,
        changed_file: Vec::new(),
        environment: "prePush".to_string(),
        global_config_fallback: Some(fallback),
        unresolved_config: None,
        config: None,
        tsconfig: None,
        head: None,
        from_git_diff: None,
        changed_files: None,
        changes: None,
        diff: None,
        diff_stdin: false,
        diff_command: None,
        entrypoints: Vec::new(),
        entrypoint_symbols: Vec::new(),
        include_symbols: false,
        diff_content: None,
        limit_percent: None,
        limit_files: None,
        direct_test_owner: false,
        format: None,
        json: false,
        full_warning_files: false,
        include_comment: false,
        include_glob: Vec::new(),
        configuration: None,
    }
}

fn workspace_plan_for(
    framework: Option<TestFramework>,
    root: &std::path::Path,
    from_git_diff: &str,
    fallback: bool,
) -> no_mistakes_core::tests::TestPlan {
    let mut args = workspace_plan_args(framework, root, fallback);
    args.from_git_diff = Some(from_git_diff.to_string());
    no_mistakes_test_plan::plan::detailed_plan(&args).unwrap()
}

fn workspace_plan_with(
    root: &std::path::Path,
    base: Option<&str>,
    head: Option<&str>,
    from_git_diff: Option<&str>,
    changed_file: Vec<PathBuf>,
    diff: Option<PathBuf>,
    fallback: bool,
) -> no_mistakes_core::tests::TestPlan {
    let mut args = workspace_plan_args(Some(TestFramework::Vitest), root, fallback);
    args.base = base.map(str::to_string);
    args.head = head.map(str::to_string);
    args.from_git_diff = from_git_diff.map(str::to_string);
    args.changed_file = changed_file;
    args.diff = diff;
    no_mistakes_test_plan::plan::detailed_plan(&args).unwrap()
}

fn workspace_plan(
    root: &std::path::Path,
    manifest: PathBuf,
    fallback: bool,
) -> no_mistakes_core::tests::TestPlan {
    workspace_plan_with(
        root,
        Some("HEAD"),
        None,
        None,
        vec![manifest],
        None,
        fallback,
    )
}

#[test]
fn nested_non_workspace_manifest_remains_available_to_broad_triggers() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/package-manifest-workspace-scope/fixture");
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let manifest = root.join("examples/tool/package.json");
    no_mistakes_core::test_support::git_init(&root);
    no_mistakes_core::test_support::git_commit_all(&root, "base");
    std::fs::copy(root.join("changes/tool-package.json"), &manifest).unwrap();

    let plan = no_mistakes_test_plan::plan::generate_plan(&PlanArgs {
        framework: Some(TestFramework::Vitest),
        root: root.clone(),
        base: Some("HEAD".to_string()),
        changed_file: vec![manifest],
        environment: "prePush".to_string(),
        global_config_fallback: Some(true),
        unresolved_config: None,
        config: None,
        tsconfig: None,
        head: None,
        from_git_diff: None,
        changed_files: None,
        changes: None,
        diff: None,
        diff_stdin: false,
        diff_command: None,
        entrypoints: Vec::new(),
        entrypoint_symbols: Vec::new(),
        include_symbols: false,
        diff_content: None,
        limit_percent: None,
        limit_files: None,
        direct_test_owner: false,
        format: None,
        json: false,
        full_warning_files: false,
        include_comment: false,
        include_glob: Vec::new(),
        configuration: None,
    })
    .unwrap();

    assert!(plan.fallback_triggered, "{plan:#?}");
    assert!(plan
        .fallback_reason
        .as_deref()
        .is_some_and(|reason| reason.contains("examples project dependency changed")));
}

#[test]
fn deleted_and_added_workspace_manifests_do_not_warn_missing_baseline() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/package-manifest-added-deleted/fixture");
    let deleted_fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let deleted_root = deleted_fixture.path().canonicalize().unwrap();
    no_mistakes_core::test_support::git_init(&deleted_root);
    no_mistakes_core::test_support::git_commit_all(&deleted_root, "base");
    std::fs::remove_file(deleted_root.join("packages/removed/package.json")).unwrap();
    no_mistakes_core::test_support::git_commit_all(&deleted_root, "head");

    let deleted_plan = workspace_plan_with(
        &deleted_root,
        None,
        None,
        Some("HEAD~1...HEAD"),
        Vec::new(),
        None,
        false,
    );
    assert!(!deleted_plan.fallback_triggered, "{deleted_plan:#?}");
    assert!(deleted_plan.selected_tests.is_empty(), "{deleted_plan:#?}");
    assert!(
        !deleted_plan
            .warnings
            .iter()
            .any(|warning| warning.r#type == "package-manifest-no-baseline"),
        "{deleted_plan:#?}"
    );
    assert!(
        serde_json::to_value(&deleted_plan)
            .unwrap()
            .get("incomplete")
            .is_none(),
        "{deleted_plan:#?}"
    );

    for framework in [Some(TestFramework::Vitest), None] {
        let deleted_fallback = workspace_plan_for(framework, &deleted_root, "HEAD~1...HEAD", true);
        assert!(deleted_fallback.fallback_triggered, "{deleted_fallback:#?}");
        assert!(
            deleted_fallback
                .selected_tests
                .iter()
                .any(|test| test.test_file == "tests/app.test.ts"),
            "{deleted_fallback:#?}"
        );
        assert!(
            !deleted_fallback
                .warnings
                .iter()
                .any(|warning| warning.r#type == "package-manifest-no-baseline"),
            "{deleted_fallback:#?}"
        );
    }

    let missing_head_plan = workspace_plan_with(
        &deleted_root,
        Some("HEAD~1"),
        Some("missing-head"),
        None,
        vec![deleted_root.join("packages/removed/package.json")],
        None,
        false,
    );
    assert!(missing_head_plan
        .warnings
        .iter()
        .any(|warning| warning.r#type == "package-manifest-no-baseline"));

    let diff_only_plan = workspace_plan_with(
        &deleted_root,
        Some("HEAD~1"),
        None,
        None,
        Vec::new(),
        Some(deleted_root.join("changes/removed.diff")),
        false,
    );
    assert!(diff_only_plan
        .warnings
        .iter()
        .any(|warning| warning.r#type == "package-manifest-no-baseline"));

    let added_fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let added_root = added_fixture.path().canonicalize().unwrap();
    no_mistakes_core::test_support::git_init(&added_root);
    no_mistakes_core::test_support::git_commit_all(&added_root, "base");
    std::fs::copy(
        added_root.join("changes/added-package.json"),
        added_root.join("packages/added/package.json"),
    )
    .unwrap();
    no_mistakes_core::test_support::git_commit_all(&added_root, "head");

    let added_plan = workspace_plan_with(
        &added_root,
        None,
        None,
        Some("HEAD~1...HEAD"),
        Vec::new(),
        None,
        false,
    );
    assert!(!added_plan.fallback_triggered, "{added_plan:#?}");
    assert!(added_plan.selected_tests.is_empty(), "{added_plan:#?}");
    assert!(
        !added_plan
            .warnings
            .iter()
            .any(|warning| warning.r#type == "package-manifest-no-baseline"),
        "{added_plan:#?}"
    );
    assert!(
        serde_json::to_value(&added_plan)
            .unwrap()
            .get("incomplete")
            .is_none(),
        "{added_plan:#?}"
    );

    let added_fallback = workspace_plan_with(
        &added_root,
        None,
        None,
        Some("HEAD~1...HEAD"),
        Vec::new(),
        None,
        true,
    );
    assert!(added_fallback.fallback_triggered, "{added_fallback:#?}");
    assert!(
        added_fallback
            .selected_tests
            .iter()
            .any(|test| test.test_file == "tests/app.test.ts"),
        "{added_fallback:#?}"
    );
    assert!(
        !added_fallback
            .warnings
            .iter()
            .any(|warning| warning.r#type == "package-manifest-no-baseline"),
        "{added_fallback:#?}"
    );

    let mut changes_args = workspace_plan_args(Some(TestFramework::Vitest), &added_root, false);
    changes_args.from_git_diff = Some("HEAD~1...HEAD".to_string());
    changes_args.changes = Some(added_root.join("changes/changes-report.json"));
    let changes_plan = no_mistakes_test_plan::plan::detailed_plan(&changes_args).unwrap();
    assert!(!changes_plan.fallback_triggered, "{changes_plan:#?}");
    assert!(changes_plan.selected_tests.is_empty(), "{changes_plan:#?}");
    assert!(
        !changes_plan
            .warnings
            .iter()
            .any(|warning| warning.r#type == "package-manifest-no-baseline"),
        "{changes_plan:#?}"
    );
}

#[test]
fn normalized_workspace_glob_scopes_a_deleted_manifest() {
    let fixture = package_manifest_plan_fixture();
    let root = fixture.path().canonicalize().unwrap();
    let manifest = root.join("workspaces/a/package.json");
    no_mistakes_core::test_support::git_init(&root);
    no_mistakes_core::test_support::git_commit_all(&root, "base");
    std::fs::copy(
        root.join("changes/pnpm-workspace-dot-path.yaml"),
        root.join("pnpm-workspace.yaml"),
    )
    .unwrap();
    std::fs::remove_file(&manifest).unwrap();

    let plan = workspace_plan_with(&root, None, None, None, vec![manifest], None, false);
    assert!(plan
        .warnings
        .iter()
        .any(|warning| warning.r#type == "package-manifest-no-baseline"));
}

#[test]
fn malformed_workspace_manifest_warns_and_obeys_fallback_policy() {
    for fallback in [false, true] {
        let fixture = package_manifest_plan_fixture();
        let root = fixture.path().canonicalize().unwrap();
        let manifest = root.join("workspaces/a/package.json");
        no_mistakes_core::test_support::git_init(&root);
        no_mistakes_core::test_support::git_commit_all(&root, "base");
        std::fs::copy(root.join("changes/workspace-a-malformed.json"), &manifest).unwrap();

        let plan = workspace_plan(&root, manifest, fallback);
        assert_eq!(plan.fallback_triggered, fallback, "{plan:#?}");
        assert!(plan
            .warnings
            .iter()
            .any(|warning| warning.r#type == "package-manifest-malformed"));
    }
}

#[test]
fn invalid_utf8_workspace_manifest_reports_missing_baseline_and_incomplete() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/package-manifest-added-deleted/fixture");
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    no_mistakes_core::test_support::git_init(&root);
    no_mistakes_core::test_support::git_commit_all(&root, "base");

    let manifest = root.join("packages/added/package.json");
    std::fs::copy(root.join("changes/invalid-utf8-package.json"), &manifest).unwrap();

    let working_tree_plan = workspace_plan(&root, manifest.clone(), false);
    assert!(
        working_tree_plan
            .warnings
            .iter()
            .any(|warning| warning.r#type == "package-manifest-no-baseline"),
        "{working_tree_plan:#?}"
    );
    assert_eq!(
        serde_json::to_value(&working_tree_plan).unwrap()["incomplete"][0]["kind"],
        "dependency-baseline-missing"
    );

    no_mistakes_core::test_support::git_commit_all(&root, "invalid-head");
    let committed_head_plan = workspace_plan_with(
        &root,
        None,
        None,
        Some("HEAD~1...HEAD"),
        Vec::new(),
        None,
        false,
    );
    assert!(
        committed_head_plan
            .warnings
            .iter()
            .any(|warning| warning.r#type == "package-manifest-no-baseline"),
        "{committed_head_plan:#?}"
    );
    assert_eq!(
        serde_json::to_value(&committed_head_plan).unwrap()["incomplete"][0]["kind"],
        "dependency-baseline-missing"
    );

    std::fs::copy(root.join("changes/added-package.json"), &manifest).unwrap();
    no_mistakes_core::test_support::git_commit_all(&root, "valid-head");
    let committed_base_plan = workspace_plan_with(
        &root,
        None,
        None,
        Some("HEAD~1...HEAD"),
        Vec::new(),
        None,
        false,
    );
    assert!(
        committed_base_plan
            .warnings
            .iter()
            .any(|warning| warning.r#type == "package-manifest-no-baseline"),
        "{committed_base_plan:#?}"
    );
    assert_eq!(
        serde_json::to_value(&committed_base_plan).unwrap()["incomplete"][0]["kind"],
        "dependency-baseline-missing"
    );
}

#[test]
fn deleted_workspace_manifest_replaced_by_regular_file_is_treated_as_absent() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/package-manifest-added-deleted/fixture");
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    no_mistakes_core::test_support::git_init(&root);
    no_mistakes_core::test_support::git_commit_all(&root, "base");

    std::fs::remove_dir_all(root.join("packages/removed")).unwrap();
    std::fs::copy(
        root.join("changes/added-package.json"),
        root.join("packages/removed"),
    )
    .unwrap();

    let plan = workspace_plan(&root, root.join("packages/removed/package.json"), false);
    assert!(!plan.fallback_triggered, "{plan:#?}");
    assert!(
        !plan
            .warnings
            .iter()
            .any(|warning| warning.r#type == "package-manifest-no-baseline"),
        "{plan:#?}"
    );
    assert!(
        serde_json::to_value(&plan)
            .unwrap()
            .get("incomplete")
            .is_none(),
        "{plan:#?}"
    );
}

#[test]
fn missing_blob_at_valid_ref_reports_missing_baseline_and_incomplete() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/package-manifest-added-deleted/fixture");
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    no_mistakes_core::test_support::git_init(&root);
    no_mistakes_core::test_support::git_commit_all(&root, "base");

    let oid_output = std::process::Command::new("git")
        .args(["rev-parse", "HEAD:packages/removed/package.json"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(oid_output.status.success());
    let oid = String::from_utf8(oid_output.stdout)
        .unwrap()
        .trim()
        .to_string();

    std::fs::remove_file(root.join("packages/removed/package.json")).unwrap();
    no_mistakes_core::test_support::git_commit_all(&root, "head");
    std::fs::remove_file(
        root.join(".git")
            .join("objects")
            .join(&oid[..2])
            .join(&oid[2..]),
    )
    .unwrap();

    let plan = workspace_plan_with(
        &root,
        Some("HEAD~1"),
        Some("HEAD"),
        None,
        vec![root.join("packages/removed/package.json")],
        None,
        false,
    );
    assert!(
        plan.warnings
            .iter()
            .any(|warning| warning.r#type == "package-manifest-no-baseline"),
        "{plan:#?}"
    );
    assert_eq!(
        serde_json::to_value(&plan).unwrap()["incomplete"][0]["kind"],
        "dependency-baseline-missing"
    );
}
