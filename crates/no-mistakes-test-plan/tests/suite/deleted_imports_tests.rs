// no-mistakes-disable-file test-correspondence: included end-to-end plan cases for snapshot ownership across graph construction and deleted imports
use no_mistakes_core::tests::PlanArgs;
use no_mistakes_test_plan::plan::{detailed_plan, generate_plan};
use std::path::{Path, PathBuf};

fn resource_plan_args(root: &Path, changed_file: PathBuf) -> PlanArgs {
    PlanArgs {
        framework: None,
        root: root.to_path_buf(),
        config: None,
        tsconfig: None,
        base: None,
        head: None,
        from_git_diff: None,
        changed_file: vec![changed_file],
        changed_files: None,
        changes: None,
        diff: None,
        diff_stdin: false,
        diff_command: None,
        entrypoints: Vec::new(),
        entrypoint_symbols: Vec::new(),
        include_symbols: false,
        diff_content: None,
        environment: "pre-push".to_string(),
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
fn external_snapshot_change_selects_its_discovered_owner_only() {
    use no_mistakes_core::tests::TestFramework::{Jest, Vitest};

    check_snapshot_owner(
        "../../fixtures/test-plan/external-snapshot-owner",
        &[Some(Vitest), Some(Jest), None],
    );
}

#[test]
fn external_snapshot_with_only_playwright_config_uses_filename_discovery() {
    check_snapshot_owner(
        "../../fixtures/test-plan/playwright-snapshot-owner",
        &[Some(no_mistakes_core::tests::TestFramework::Vitest), None],
    );
}

fn check_snapshot_owner(
    source: &str,
    frameworks: &[Option<no_mistakes_core::tests::TestFramework>],
) {
    let source = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &no_mistakes_invocation::RepoPath::resolve_os_path(
            Path::new(env!("CARGO_MANIFEST_DIR")),
            source,
        ),
    );
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let snapshot = "__snapshots__/reader.test.ts.snap";
    no_mistakes_core::test_support::git_init(&root);
    no_mistakes_core::test_support::git_add_all(&root);
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["rm", "--cached", "--", snapshot])
        .output()
        .unwrap();
    assert!(output.status.success());
    for &framework in frameworks {
        let mut args = resource_plan_args(
            &root,
            no_mistakes_invocation::RepoPath::resolve_os_path(&root, snapshot),
        );
        args.framework = framework;
        let plan = generate_plan(&args).unwrap();
        assert_eq!(plan.selected_tests.len(), 1);
        assert_eq!(plan.selected_tests[0].test_file, "reader.test.ts");
        assert!(!plan.fallback_triggered);
        for unrelated in [
            "__snapshots__/excluded.test.ts.snap",
            "__snapshots__/absent.test.ts.snap",
            "other/reader.test.ts.snap",
        ] {
            args.changed_file = vec![no_mistakes_invocation::RepoPath::resolve_os_path(
                &root, unrelated,
            )];
            let unrelated_plan = generate_plan(&args).unwrap();
            assert!(
                unrelated_plan.selected_tests.is_empty(),
                "{framework:?} {unrelated}: {:?}",
                unrelated_plan.selected_tests
            );
            assert_eq!(
                unrelated_plan.unaccounted_changed_files,
                [unrelated],
                "{framework:?} {unrelated}"
            );
        }
    }

    let unrelated_impact =
        no_mistakes_test_plan::impact::generate_impact_plan(&no_mistakes_core::tests::ImpactArgs {
            entrypoints: vec!["other/reader.test.ts.snap".to_owned()],
            entrypoint_symbols: Vec::new(),
            include_symbols: false,
            root: root.clone(),
            config: None,
            tsconfig: None,
            format: None,
            json: true,
        })
        .unwrap();
    assert!(unrelated_impact.selected_tests.is_empty());

    let impact =
        no_mistakes_test_plan::impact::generate_impact_plan(&no_mistakes_core::tests::ImpactArgs {
            entrypoints: vec![snapshot.to_owned()],
            entrypoint_symbols: Vec::new(),
            include_symbols: false,
            root: root.clone(),
            config: None,
            tsconfig: None,
            format: None,
            json: true,
        })
        .unwrap();
    assert_eq!(impact.selected_tests.len(), 1);
    assert_eq!(impact.selected_tests[0].test_file, "reader.test.ts");
    no_mistakes_core::test_support::git_commit_all(&root, "baseline");
    let changed = no_mistakes_invocation::RepoPath::resolve_os_path(&root, snapshot);
    std::fs::remove_file(&changed).unwrap();
    no_mistakes_core::test_support::git_commit_all(&root, "delete snapshot");
    let mut args = resource_plan_args(&root, changed);
    args.changed_file.clear();
    args.base = Some("HEAD~1".to_owned());
    args.head = Some("HEAD".to_owned());
    for &framework in frameworks {
        args.framework = framework;
        let deleted = generate_plan(&args).unwrap();
        assert_eq!(deleted.selected_tests.len(), 1);
        assert_eq!(deleted.selected_tests[0].test_file, "reader.test.ts");
        if framework.is_none() {
            assert!(deleted
                .warnings
                .iter()
                .any(|warning| warning.r#type == "deleted-file" && warning.file == snapshot));
        }
    }
}

include!("snapshot_files_tests.rs");
