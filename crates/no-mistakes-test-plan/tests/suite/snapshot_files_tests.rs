// no-mistakes-disable-file test-correspondence: included end-to-end plan cases for snapshot file filtering and runner ownership
fn saved_snapshot_fixture(name: &str) -> (tempfile::TempDir, std::path::PathBuf) {
    let source = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &no_mistakes_invocation::RepoPath::resolve_os_path(
            Path::new(env!("CARGO_MANIFEST_DIR")),
            &format!("../../fixtures/test-plan/{name}"),
        ),
    );
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    (fixture, root)
}

fn impact_plan(root: &Path, entry: &str) -> no_mistakes_core::tests::TestPlan {
    no_mistakes_test_plan::impact::generate_impact_plan(&no_mistakes_core::tests::ImpactArgs {
        entrypoints: vec![entry.to_owned()],
        entrypoint_symbols: Vec::new(),
        include_symbols: false,
        root: root.to_path_buf(),
        config: None,
        tsconfig: None,
        format: None,
        json: true,
    })
    .unwrap()
}

fn assert_unowned_snapshot(
    root: &Path,
    frameworks: &[Option<no_mistakes_core::tests::TestFramework>],
    snapshot: &str,
) {
    for &framework in frameworks {
        let mut args = resource_plan_args(
            root,
            no_mistakes_invocation::RepoPath::resolve_os_path(root, snapshot),
        );
        args.framework = framework;
        let plan = detailed_plan(&args).unwrap();
        assert!(
            plan.selected_tests.is_empty(),
            "{framework:?} {snapshot}: {:?}",
            plan.selected_tests
        );
        assert_eq!(
            plan.unaccounted_changed_files,
            [snapshot],
            "{framework:?} {snapshot}"
        );
    }
    let impact = impact_plan(root, snapshot);
    assert!(
        impact.selected_tests.is_empty(),
        "impact {snapshot}: {:?}",
        impact.selected_tests
    );
}

fn assert_owned_snapshot_lifecycle(
    root: &Path,
    frameworks: &[Option<no_mistakes_core::tests::TestFramework>],
    owned: &[&str],
    test_file: &str,
    unowned: &[&str],
) {
    no_mistakes_core::test_support::git_init(root);
    no_mistakes_core::test_support::git_add_all(root);
    for &snapshot in owned {
        let output = std::process::Command::new("git")
            .arg("-C")
            .arg(root)
            .args(["rm", "--cached", "--", snapshot])
            .output()
            .unwrap();
        assert!(output.status.success());
        for &framework in frameworks {
            let mut args = resource_plan_args(
                root,
                no_mistakes_invocation::RepoPath::resolve_os_path(root, snapshot),
            );
            args.framework = framework;
            let plan = detailed_plan(&args).unwrap();
            assert_eq!(plan.selected_tests.len(), 1, "{framework:?} {snapshot}");
            assert_eq!(
                plan.selected_tests[0].test_file, test_file,
                "{framework:?} {snapshot}"
            );
            assert!(!plan.fallback_triggered, "{framework:?} {snapshot}");
            assert!(
                plan.unaccounted_changed_files.is_empty(),
                "{framework:?} {snapshot}: {:?}",
                plan.unaccounted_changed_files
            );
        }
        let impact = impact_plan(root, snapshot);
        assert_eq!(impact.selected_tests.len(), 1, "impact {snapshot}");
        assert_eq!(impact.selected_tests[0].test_file, test_file);
    }
    for &snapshot in unowned {
        assert_unowned_snapshot(root, frameworks, snapshot);
    }

    no_mistakes_core::test_support::git_commit_all(root, "baseline");
    let primary = owned[0];
    let changed = no_mistakes_invocation::RepoPath::resolve_os_path(root, primary);
    std::fs::remove_file(&changed).unwrap();
    no_mistakes_core::test_support::git_commit_all(root, "delete snapshot");
    let mut args = resource_plan_args(root, changed);
    args.changed_file.clear();
    args.base = Some("HEAD~1".to_owned());
    args.head = Some("HEAD".to_owned());
    for &framework in frameworks {
        args.framework = framework;
        let deleted = detailed_plan(&args).unwrap();
        assert_eq!(deleted.selected_tests.len(), 1, "deleted {framework:?}");
        assert_eq!(deleted.selected_tests[0].test_file, test_file);
        if framework.is_none() {
            assert!(deleted
                .warnings
                .iter()
                .any(|warning| warning.r#type == "deleted-file" && warning.file == primary));
        }
    }
}

#[test]
fn unconfigured_generic_vitest_playwright_and_php_never_schedule_snapshots_as_tests() {
    use no_mistakes_core::tests::TestFramework::{Php, Playwright, Vitest};

    let (_fixture, root) = saved_snapshot_fixture("snapshot-files-unconfigured");
    let frameworks = [None, Some(Vitest), Some(Playwright), Some(Php)];
    for snapshot in [
        "other/lantern.test.ts.snap",
        "src/__tests__/pebble.test.ts.snap",
        "src/__tests__/__snapshots__/pebble.ts.snap",
        "other/kettle.test.ts.snap.new",
        "tests/e2e/harbor.spec.ts.snap",
        "app/tests/__snapshots__/InvoiceTest__1.php",
        "app/tests/InvoiceTest.php.snap",
        "crates/core/tests/snapshots/core__render.snap",
    ] {
        assert_unowned_snapshot(&root, &frameworks, snapshot);
    }

    let pw_snapshot = "tests/e2e/harbor.spec.ts-snapshots/hero-chromium-linux.png";
    for framework in [None, Some(Playwright)] {
        let mut args = resource_plan_args(
            &root,
            no_mistakes_invocation::RepoPath::resolve_os_path(&root, pw_snapshot),
        );
        args.framework = framework;
        let plan = detailed_plan(&args).unwrap();
        assert_eq!(plan.selected_tests.len(), 1, "{framework:?}");
        assert_eq!(
            plan.selected_tests[0].test_file, "tests/e2e/harbor.spec.ts",
            "{framework:?}"
        );
    }

    let mut fallback = resource_plan_args(
        &root,
        no_mistakes_invocation::RepoPath::resolve_os_path(&root, "package.json"),
    );
    fallback.global_config_fallback = Some(true);
    fallback.changed_file.push(
        no_mistakes_invocation::RepoPath::resolve_os_path(&root, "other/lantern.test.ts.snap"),
    );
    let plan = detailed_plan(&fallback).unwrap();
    assert!(plan.fallback_triggered);
    assert!(
        plan.selected_tests
            .iter()
            .any(|test| test.test_file == "src/lantern.test.ts"),
        "{:?}",
        plan.selected_tests
    );
    assert!(
        plan.selected_tests
            .iter()
            .all(|test| !no_mistakes_core::codebase::testing_analysis::snapshot_files::is_snapshot_path(
                &test.test_file
            )),
        "{:?}",
        plan.selected_tests
    );
    assert_eq!(
        plan.unaccounted_changed_files,
        ["other/lantern.test.ts.snap"]
    );
}

#[test]
fn broad_vitest_and_jest_globs_never_schedule_snapshots_as_tests() {
    use no_mistakes_core::tests::TestFramework::{Jest, Vitest};

    let (_fixture, root) = saved_snapshot_fixture("snapshot-files-broad-vitest-jest");
    let frameworks = [None, Some(Vitest), Some(Jest)];
    for snapshot in ["other/meadow.test.ts.snap", "src/__tests__/orphan.snap"] {
        assert_unowned_snapshot(&root, &frameworks, snapshot);
    }
}

#[test]
fn playwright_snapshots_select_owning_spec_and_leave_unowned_unaccounted() {
    let (_fixture, root) = saved_snapshot_fixture("snapshot-files-playwright");
    assert_owned_snapshot_lifecycle(
        &root,
        &[Some(no_mistakes_core::tests::TestFramework::Playwright), None],
        &[
            "e2e/harbor.spec.ts-snapshots/hero-chromium-linux.png",
            "e2e/harbor.spec.ts-snapshots/nested/panel-linux.txt",
        ],
        "e2e/harbor.spec.ts",
        &[
            "e2e/skipped.spec.ts-snapshots/hero-chromium-linux.png",
            "e2e/orphan.spec.ts-snapshots/hero-chromium-linux.png",
        ],
    );
}

#[test]
fn bun_external_snapshots_select_owning_test_and_leave_unowned_unaccounted() {
    let (_fixture, root) = saved_snapshot_fixture("snapshot-files-bun");
    assert_owned_snapshot_lifecycle(
        &root,
        &[Some(no_mistakes_core::tests::TestFramework::Bun), None],
        &["__snapshots__/lantern.test.ts.snap"],
        "lantern.test.ts",
        &[
            "__snapshots__/skipped.test.ts.snap",
            "other/lantern.test.ts.snap",
        ],
    );
}

fn impact_plan_with_config(
    root: &Path,
    config: &str,
    entries: &[&str],
) -> no_mistakes_core::tests::TestPlan {
    no_mistakes_test_plan::impact::generate_impact_plan(&no_mistakes_core::tests::ImpactArgs {
        entrypoints: entries.iter().map(|entry| (*entry).to_owned()).collect(),
        entrypoint_symbols: Vec::new(),
        include_symbols: false,
        root: root.to_path_buf(),
        config: Some(no_mistakes_invocation::RepoPath::resolve_os_path(
            root, config,
        )),
        tsconfig: None,
        format: None,
        json: true,
    })
    .unwrap()
}

#[test]
fn node_sibling_snapshots_select_owning_test_and_leave_unowned_unaccounted() {
    let (_fixture, root) = saved_snapshot_fixture("snapshot-files-node");
    assert_owned_snapshot_lifecycle(
        &root,
        &[Some(no_mistakes_core::tests::TestFramework::Node), None],
        &["test/kettle.test.mjs.snapshot"],
        "test/kettle.test.mjs",
        &[
            "test/skipped.test.mjs.snapshot",
            "test/orphan.test.mjs.snapshot",
        ],
    );
}

#[test]
fn impact_always_include_surfaces_excluded_snapshot_owners_across_runners() {
    use no_mistakes_core::tests::TestFramework::{Bun, Jest, Node, Playwright, Vitest};

    let (_fixture, root) = saved_snapshot_fixture("snapshot-files-impact-override");
    let cases = [
        (
            Vitest,
            "vitest/__snapshots__/skipped.test.ts.snap",
            "vitest/skipped.test.ts",
        ),
        (
            Jest,
            "jest/__snapshots__/skipped.test.ts.snap",
            "jest/skipped.test.ts",
        ),
        (
            Bun,
            "bun/__snapshots__/skipped.test.ts.snap",
            "bun/skipped.test.ts",
        ),
        (
            Node,
            "node/skipped.test.mjs.snapshot",
            "node/skipped.test.mjs",
        ),
        (
            Playwright,
            "e2e/skipped.spec.ts-snapshots/hero-chromium-linux.png",
            "e2e/skipped.spec.ts",
        ),
    ];

    for (runner, snapshot, test_file) in cases {
        let base_impact = impact_plan_with_config(&root, ".no-mistakes.yml", &[snapshot]);
        assert!(
            base_impact.selected_tests.is_empty(),
            "base impact {runner:?} {snapshot}: {:?}",
            base_impact.selected_tests
        );

        let override_impact = impact_plan_with_config(&root, "override.yml", &[snapshot]);
        let selected = override_impact
            .selected_tests
            .iter()
            .map(|test| test.test_file.as_str())
            .collect::<Vec<_>>();
        assert_eq!(selected, [test_file], "override impact {runner:?}");

        for framework in [None, Some(runner)] {
            let mut args = resource_plan_args(
                &root,
                no_mistakes_invocation::RepoPath::resolve_os_path(&root, snapshot),
            );
            args.config = Some(no_mistakes_invocation::RepoPath::resolve_os_path(
                &root,
                "override.yml",
            ));
            args.framework = framework;
            let plan = generate_plan(&args).unwrap();
            assert!(
                plan.selected_tests.is_empty(),
                "plan {framework:?} {snapshot}: {:?}",
                plan.selected_tests
            );
            assert_eq!(
                plan.unaccounted_changed_files,
                [snapshot],
                "plan {framework:?} {snapshot}"
            );
        }
    }

    let all_snapshots = cases
        .iter()
        .map(|&(_, snapshot, _)| snapshot)
        .collect::<Vec<_>>();
    let mut expected = cases
        .iter()
        .map(|&(_, _, test_file)| test_file)
        .collect::<Vec<_>>();
    expected.sort_unstable();
    let batched = impact_plan_with_config(&root, "override.yml", &all_snapshots);
    let mut actual = batched
        .selected_tests
        .iter()
        .map(|test| test.test_file.as_str())
        .collect::<Vec<_>>();
    actual.sort_unstable();
    assert_eq!(actual, expected);
}
