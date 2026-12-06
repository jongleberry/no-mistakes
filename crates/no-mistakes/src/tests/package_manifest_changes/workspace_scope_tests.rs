use crate::tests::{PlanArgs, TestFramework};
use std::path::PathBuf;

fn package_manifest_plan_fixture() -> tempfile::TempDir {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/package-manifest-plan/fixture");
    crate::test_support::materialize_saved_fixture(&source)
}

fn workspace_plan_with(
    root: &std::path::Path,
    base: Option<&str>,
    head: Option<&str>,
    from_git_diff: Option<&str>,
    changed_file: Vec<PathBuf>,
    diff: Option<PathBuf>,
    fallback: bool,
) -> crate::tests::TestPlan {
    crate::tests::plan::generate_plan(&PlanArgs {
        framework: Some(TestFramework::Vitest),
        root: root.to_path_buf(),
        base: base.map(str::to_string),
        changed_file,
        environment: "prePush".to_string(),
        global_config_fallback: Some(fallback),
        unresolved_config: None,
        config: None,
        tsconfig: None,
        head: head.map(str::to_string),
        from_git_diff: from_git_diff.map(str::to_string),
        changed_files: None,
        changes: None,
        diff,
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
        include_comment: false,
        include_glob: Vec::new(),
    })
    .unwrap()
}

fn workspace_plan(
    root: &std::path::Path,
    manifest: PathBuf,
    fallback: bool,
) -> crate::tests::TestPlan {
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
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let manifest = root.join("examples/tool/package.json");
    crate::test_support::git_init(&root);
    crate::test_support::git_commit_all(&root, "base");
    std::fs::copy(root.join("changes/tool-package.json"), &manifest).unwrap();

    let plan = crate::tests::plan::generate_plan(&PlanArgs {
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
        include_comment: false,
        include_glob: Vec::new(),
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
    let deleted_fixture = crate::test_support::materialize_saved_fixture(&source);
    let deleted_root = deleted_fixture.path().canonicalize().unwrap();
    crate::test_support::git_init(&deleted_root);
    crate::test_support::git_commit_all(&deleted_root, "base");
    std::fs::remove_file(deleted_root.join("packages/removed/package.json")).unwrap();
    crate::test_support::git_commit_all(&deleted_root, "head");

    let deleted_plan = workspace_plan_with(
        &deleted_root,
        None,
        None,
        Some("HEAD~1...HEAD"),
        Vec::new(),
        None,
        false,
    );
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

    let added_fixture = crate::test_support::materialize_saved_fixture(&source);
    let added_root = added_fixture.path().canonicalize().unwrap();
    crate::test_support::git_init(&added_root);
    crate::test_support::git_commit_all(&added_root, "base");
    std::fs::copy(
        added_root.join("changes/added-package.json"),
        added_root.join("packages/added/package.json"),
    )
    .unwrap();
    crate::test_support::git_commit_all(&added_root, "head");

    let added_plan = workspace_plan_with(
        &added_root,
        None,
        None,
        Some("HEAD~1...HEAD"),
        Vec::new(),
        None,
        false,
    );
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
}

#[test]
fn normalized_workspace_glob_scopes_a_deleted_manifest() {
    let fixture = package_manifest_plan_fixture();
    let root = fixture.path().canonicalize().unwrap();
    let manifest = root.join("workspaces/a/package.json");
    crate::test_support::git_init(&root);
    crate::test_support::git_commit_all(&root, "base");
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
        crate::test_support::git_init(&root);
        crate::test_support::git_commit_all(&root, "base");
        std::fs::copy(root.join("changes/workspace-a-malformed.json"), &manifest).unwrap();

        let plan = workspace_plan(&root, manifest, fallback);
        assert_eq!(plan.fallback_triggered, fallback, "{plan:#?}");
        assert!(plan
            .warnings
            .iter()
            .any(|warning| warning.r#type == "package-manifest-malformed"));
    }
}
