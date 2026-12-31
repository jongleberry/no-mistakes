// no-mistakes-disable-file test-correspondence: exercises package manifest handling through tests plan
use no_mistakes_core::test_support::{git_commit_all, git_init, materialize_saved_fixture};
use no_mistakes_core::tests::{PlanArgs, TestFramework};
use std::path::PathBuf;

#[test]
fn untraceable_lockfile_dependency_falls_back_even_when_another_dependency_is_reachable() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/pnpm-traceability/fixture");
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    git_init(&root);
    git_commit_all(&root, "base");
    let lockfile = root.join("pnpm-lock.yaml");
    std::fs::copy(root.join("changes/pnpm-lock.yaml"), &lockfile).unwrap();

    let plan = no_mistakes_test_plan::plan::generate_plan(&PlanArgs {
        framework: Some(TestFramework::Vitest),
        root: root.clone(),
        config: None,
        tsconfig: None,
        base: Some("HEAD".to_string()),
        head: None,
        from_git_diff: None,
        changed_file: vec![lockfile],
        changed_files: None,
        changes: None,
        diff: None,
        diff_stdin: false,
        diff_command: None,
        entrypoints: Vec::new(),
        entrypoint_symbols: Vec::new(),
        include_symbols: false,
        diff_content: None,
        environment: "prePush".to_string(),
        limit_percent: None,
        limit_files: None,
        global_config_fallback: Some(true),
        unresolved_config: None,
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
    assert!(plan.warnings.iter().any(|warning| {
        warning.r#type == "package-dependency-untraceable"
            && warning.message.contains("untraceable-leaf")
    }));
}

fn workspace_plan_args(root: PathBuf) -> PlanArgs {
    PlanArgs {
        framework: Some(TestFramework::Vitest),
        root,
        config: None,
        tsconfig: None,
        base: Some("HEAD~1".to_string()),
        head: Some("HEAD".to_string()),
        from_git_diff: None,
        changed_file: Vec::new(),
        changed_files: None,
        changes: None,
        diff: None,
        diff_stdin: false,
        diff_command: None,
        entrypoints: Vec::new(),
        entrypoint_symbols: Vec::new(),
        include_symbols: false,
        diff_content: None,
        environment: "pullRequest".to_string(),
        limit_percent: None,
        limit_files: None,
        global_config_fallback: None,
        unresolved_config: None,
        direct_test_owner: false,
        format: None,
        json: false,
        full_warning_files: false,
        include_comment: false,
        include_glob: Vec::new(),
        configuration: None,
    }
}

#[test]
fn direct_workspace_dependency_bump_selects_importing_vitest_test_without_warning() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/pnpm-workspace-direct-bump/fixture");
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    git_init(&root);
    git_commit_all(&root, "base");
    std::fs::copy(
        root.join("changes/app/package.json"),
        root.join("app/package.json"),
    )
    .unwrap();
    std::fs::copy(
        root.join("changes/pnpm-lock.yaml"),
        root.join("pnpm-lock.yaml"),
    )
    .unwrap();
    git_commit_all(&root, "bump direct dependency");

    let plan = no_mistakes_test_plan::plan::detailed_plan(&workspace_plan_args(root)).unwrap();

    assert!(!plan.fallback_triggered, "{plan:#?}");
    assert!(plan.warnings.is_empty(), "{plan:#?}");
    assert_eq!(plan.selected_tests.len(), 1, "{plan:#?}");
    assert_eq!(plan.selected_tests[0].test_file, "app/src/index.test.ts");
    assert_eq!(
        plan.selected_tests[0]
            .reasons
            .iter()
            .map(|reason| reason.changed_file.as_str())
            .collect::<Vec<_>>(),
        vec!["app/package.json", "pnpm-lock.yaml"]
    );
    insta::assert_snapshot!(
        "pnpm_workspace_direct_bump_with_child",
        serde_json::to_string_pretty(&plan).unwrap()
    );
}

#[test]
fn transitive_only_workspace_dependency_bump_warns_untraceable() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/pnpm-workspace-transitive-only/fixture");
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    git_init(&root);
    git_commit_all(&root, "base");
    std::fs::copy(
        root.join("changes/pnpm-lock.yaml"),
        root.join("pnpm-lock.yaml"),
    )
    .unwrap();
    git_commit_all(&root, "bump transitive dependency");

    let plan = no_mistakes_test_plan::plan::generate_plan(&workspace_plan_args(root)).unwrap();

    assert!(!plan.fallback_triggered, "{plan:#?}");
    assert!(plan.selected_tests.is_empty(), "{plan:#?}");
    assert_eq!(plan.warnings.len(), 1, "{plan:#?}");
    assert_eq!(plan.warnings[0].r#type, "package-dependency-untraceable");
    assert_eq!(plan.warnings[0].file, "pnpm-lock.yaml");
    assert!(
        plan.warnings[0].message.contains("unimported-parent"),
        "{plan:#?}"
    );
    insta::assert_snapshot!(
        "pnpm_workspace_transitive_only_unimported_parent",
        serde_json::to_string_pretty(&plan).unwrap()
    );
}

#[test]
fn hoisted_transitive_child_still_selects_direct_importer_test_without_warning() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/pnpm-workspace-hoisted-child/fixture");
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    git_init(&root);
    git_commit_all(&root, "base");
    std::fs::copy(
        root.join("changes/pnpm-lock.yaml"),
        root.join("pnpm-lock.yaml"),
    )
    .unwrap();
    git_commit_all(&root, "bump hoisted child");

    let plan = no_mistakes_test_plan::plan::detailed_plan(&workspace_plan_args(root)).unwrap();

    assert!(!plan.fallback_triggered, "{plan:#?}");
    assert!(plan.warnings.is_empty(), "{plan:#?}");
    let selected: Vec<_> = plan
        .selected_tests
        .iter()
        .map(|test| test.test_file.as_str())
        .collect();
    assert_eq!(
        selected,
        vec!["app/src/hoisted.test.ts", "app/src/parent.test.ts"]
    );
}

#[test]
fn frameworkless_plan_warns_when_imported_parent_has_no_test_and_skips_covered_child() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/pnpm-workspace-direct-bump/fixture");
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    std::fs::remove_file(root.join("app/src/index.test.ts")).unwrap();
    git_init(&root);
    git_commit_all(&root, "base");
    std::fs::copy(
        root.join("changes/app/package.json"),
        root.join("app/package.json"),
    )
    .unwrap();
    std::fs::copy(
        root.join("changes/pnpm-lock.yaml"),
        root.join("pnpm-lock.yaml"),
    )
    .unwrap();
    git_commit_all(&root, "bump parent and child");

    let mut args = workspace_plan_args(root);
    args.framework = None;
    let plan = no_mistakes_test_plan::plan::generate_plan(&args).unwrap();

    assert!(!plan.fallback_triggered, "{plan:#?}");
    assert!(plan.selected_tests.is_empty(), "{plan:#?}");
    assert!(plan.warnings.iter().any(|warning| {
        warning.r#type == "package-dependency-untraceable" && warning.file == "pnpm-lock.yaml"
    }));
}

#[test]
fn pnpm_peer_bump_selects_only_the_peer_importer() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/pnpm-impact/peer-bump/fixture");
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    git_init(&root);
    git_commit_all(&root, "base");
    for file in ["worker/package.json", "pnpm-lock.yaml"] {
        std::fs::copy(root.join("changes").join(file), root.join(file)).unwrap();
    }
    git_commit_all(&root, "bump peer");

    let plan = no_mistakes_test_plan::plan::generate_plan(&workspace_plan_args(root)).unwrap();
    assert!(!plan.fallback_triggered, "{plan:#?}");
    assert!(plan.warnings.is_empty(), "{plan:#?}");
    assert_eq!(plan.selected_tests.len(), 1, "{plan:#?}");
    assert_eq!(plan.selected_tests[0].test_file, "worker/types.test.ts");
    insta::assert_snapshot!(
        "pnpm_peer_bump",
        serde_json::to_string_pretty(&plan).unwrap()
    );
}

#[test]
fn covered_peer_does_not_trigger_global_fallback() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/pnpm-impact/covered-workspace");
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    git_init(&root);
    git_commit_all(&root, "base");
    std::fs::copy(
        root.join("changes/pnpm-lock.yaml"),
        root.join("pnpm-lock.yaml"),
    )
    .unwrap();
    git_commit_all(&root, "change ordinary child and rebind peer");
    let mut args = workspace_plan_args(root);
    args.global_config_fallback = Some(true);
    let plan = no_mistakes_test_plan::plan::generate_plan(&args).unwrap();
    assert!(!plan.fallback_triggered, "{plan:#?}");
    assert!(plan.warnings.is_empty(), "{plan:#?}");
    assert_eq!(plan.selected_tests.len(), 1, "{plan:#?}");
    assert_eq!(plan.selected_tests[0].test_file, "app/view.test.ts");
}

#[test]
fn peer_selection_distinguishes_auto_installs_from_patched_carriers() {
    for (case, expected) in [
        ("auto", "app/view.test.ts"),
        ("sibling", "app/view.test.ts"),
        ("stale", "app/view.test.ts"),
        ("stale-parent", "app/view.test.ts"),
        ("stale-alias", "app/view.test.ts"),
        ("patched", "app/types.test.ts"),
    ] {
        let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!(
            "../../fixtures/test-plan/pnpm-impact/peer-{case}/fixture"
        ));
        let fixture = materialize_saved_fixture(&source);
        let root = fixture.path().canonicalize().unwrap();
        git_init(&root);
        git_commit_all(&root, "base");
        std::fs::copy(
            root.join("changes/pnpm-lock.yaml"),
            root.join("pnpm-lock.yaml"),
        )
        .unwrap();
        git_commit_all(&root, "bump peer");
        let mut args = workspace_plan_args(root);
        for fallback in [false, true] {
            args.global_config_fallback = Some(fallback);
            let plan = no_mistakes_test_plan::plan::generate_plan(&args).unwrap();
            assert!(!plan.fallback_triggered, "{case}: {plan:#?}");
            assert!(plan.warnings.is_empty(), "{case}: {plan:#?}");
            assert_eq!(plan.selected_tests.len(), 1, "{case}: {plan:#?}");
            assert_eq!(plan.selected_tests[0].test_file, expected, "{case}");
            if case == "stale" && !fallback {
                insta::assert_snapshot!(
                    "pnpm_fixed_peer_pin",
                    serde_json::to_string_pretty(&plan).unwrap()
                );
            }
        }
    }
}
