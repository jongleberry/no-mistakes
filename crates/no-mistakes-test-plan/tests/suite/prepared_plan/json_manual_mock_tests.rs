// no-mistakes-disable-file test-correspondence: end-to-end JSON manual mock plan tests under src/tests/
use super::*;
use no_mistakes_invocation::RepoPath;

fn fixture_copy() -> (tempfile::TempDir, PathBuf) {
    let source =
        no_mistakes_core::codebase::ts_resolver::normalize_path(&RepoPath::resolve_os_path(
            Path::new(env!("CARGO_MANIFEST_DIR")),
            "../../fixtures/test-plan/json-manual-mock",
        ));
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    (fixture, root)
}

fn assert_selected(plan: &no_mistakes_core::tests::TestPlan, expected: &[&str], context: &str) {
    let mut selected: Vec<_> = plan
        .selected_tests
        .iter()
        .map(|test| test.test_file.as_str())
        .collect();
    selected.sort_unstable();
    assert_eq!(selected, expected, "{context}");
    assert!(!plan.fallback_triggered, "{context}");
}

#[test]
fn changed_json_manual_mock_selects_only_mocking_consumer_and_keeps_ts_precedence() {
    let (_fixture, root) = fixture_copy();
    for (framework, changed, expected) in [
        (
            TestFramework::Vitest,
            "__mocks__/meadow.json",
            "alder-vitest.test.ts",
        ),
        (
            TestFramework::Jest,
            "__mocks__/meadow.json",
            "alder-jest.test.ts",
        ),
        (
            TestFramework::Jest,
            "mapped/__mocks__/pebble.json",
            "larch-jest.test.ts",
        ),
        (
            TestFramework::Vitest,
            "__mocks__/meadow.ts",
            "birch-vitest.test.ts",
        ),
        (
            TestFramework::Jest,
            "__mocks__/meadow.ts",
            "birch-jest.test.ts",
        ),
    ] {
        let mut args = framework_args(&root, framework);
        args.changed_file = vec![RepoPath::resolve_os_path(&root, changed)];
        let plan = no_mistakes_core::tests::plan::generate_plan(&args).unwrap();
        assert_selected(&plan, &[expected], &format!("{framework:?} {changed}"));
    }
}

#[test]
fn added_json_manual_mock_selects_consumer_when_untracked_and_when_committed() {
    let (_fixture, root) = fixture_copy();
    no_mistakes_core::test_support::git_init(&root);
    no_mistakes_core::test_support::git_add_all(&root);
    let output = std::process::Command::new("git")
        .current_dir(&root)
        .args([
            "rm",
            "--cached",
            "--",
            "__mocks__/meadow.json",
            "mapped/__mocks__/pebble.json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let commit = std::process::Command::new("git")
        .current_dir(&root)
        .args([
            "-c",
            "user.name=no-mistakes tests",
            "-c",
            "user.email=no-mistakes-tests@example.invalid",
            "commit",
            "-q",
            "-m",
            "baseline without json mocks",
        ])
        .output()
        .unwrap();
    assert!(commit.status.success());

    for (framework, changed, expected) in [
        (
            TestFramework::Vitest,
            "__mocks__/meadow.json",
            "alder-vitest.test.ts",
        ),
        (
            TestFramework::Jest,
            "__mocks__/meadow.json",
            "alder-jest.test.ts",
        ),
        (
            TestFramework::Jest,
            "mapped/__mocks__/pebble.json",
            "larch-jest.test.ts",
        ),
    ] {
        let mut args = framework_args(&root, framework);
        args.changed_file = vec![RepoPath::resolve_os_path(&root, changed)];
        let plan = no_mistakes_core::tests::plan::generate_plan(&args).unwrap();
        assert_selected(
            &plan,
            &[expected],
            &format!("untracked {framework:?} {changed}"),
        );
    }

    no_mistakes_core::test_support::git_commit_all(&root, "add json mocks");
    for (framework, expected) in [
        (TestFramework::Vitest, vec!["alder-vitest.test.ts"]),
        (
            TestFramework::Jest,
            vec!["alder-jest.test.ts", "larch-jest.test.ts"],
        ),
    ] {
        let mut args = framework_args(&root, framework);
        args.changed_file.clear();
        args.base = Some("HEAD~1".to_owned());
        args.head = Some("HEAD".to_owned());
        let plan = no_mistakes_core::tests::plan::generate_plan(&args).unwrap();
        assert_selected(&plan, &expected, &format!("committed add {framework:?}"));
    }
}

#[test]
fn deleted_json_manual_mock_selects_consumer_in_worktree_and_in_git_diff() {
    let (_fixture, root) = fixture_copy();
    no_mistakes_core::test_support::git_init(&root);
    no_mistakes_core::test_support::git_commit_all(&root, "baseline with json mocks");
    std::fs::remove_file(RepoPath::resolve_os_path(&root, "__mocks__/meadow.json")).unwrap();
    std::fs::remove_file(RepoPath::resolve_os_path(
        &root,
        "mapped/__mocks__/pebble.json",
    ))
    .unwrap();

    for (framework, changed, expected) in [
        (
            TestFramework::Vitest,
            "__mocks__/meadow.json",
            "alder-vitest.test.ts",
        ),
        (
            TestFramework::Jest,
            "__mocks__/meadow.json",
            "alder-jest.test.ts",
        ),
        (
            TestFramework::Jest,
            "mapped/__mocks__/pebble.json",
            "larch-jest.test.ts",
        ),
    ] {
        let mut args = framework_args(&root, framework);
        args.changed_file = vec![RepoPath::resolve_os_path(&root, changed)];
        let plan = no_mistakes_core::tests::plan::generate_plan(&args).unwrap();
        assert_selected(
            &plan,
            &[expected],
            &format!("worktree delete {framework:?} {changed}"),
        );
    }

    let mut missing_args = framework_args(&root, TestFramework::Jest);
    missing_args.changed_file = vec![RepoPath::resolve_os_path(&root, "__mocks__/missing.json")];
    let missing_plan = no_mistakes_core::tests::plan::generate_plan(&missing_args).unwrap();
    assert_selected(&missing_plan, &[], "unknown missing json mock");
    assert!(missing_plan
        .warnings
        .iter()
        .any(|warning| warning.r#type == "unknown-changed-file"
            && warning.file == "__mocks__/missing.json"));

    no_mistakes_core::test_support::git_commit_all(&root, "delete json mocks");
    for (framework, expected) in [
        (TestFramework::Vitest, vec!["alder-vitest.test.ts"]),
        (
            TestFramework::Jest,
            vec!["alder-jest.test.ts", "larch-jest.test.ts"],
        ),
    ] {
        let mut args = framework_args(&root, framework);
        args.changed_file.clear();
        args.base = Some("HEAD~1".to_owned());
        args.head = Some("HEAD".to_owned());
        let plan = no_mistakes_core::tests::plan::generate_plan(&args).unwrap();
        assert_selected(&plan, &expected, &format!("committed delete {framework:?}"));
    }
}

#[test]
fn manual_mock_paths_and_forwarded_runners() {
    let source = RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/test-plan/unknown-manual",
    );
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    for (framework, suffix, module, second, unrelated) in [
        (
            TestFramework::Vitest,
            "vitest.test.js",
            "leaf.js",
            "other.js",
            "vbridge.js",
        ),
        (
            TestFramework::Jest,
            "jest.test.ts",
            "leaf-j.cjs",
            "other-j.cjs",
            "bridge.js",
        ),
    ] {
        for (changed, names) in [
            (
                format!("__mocks__/{module}"),
                vec!["constant", "forwarded", "literal", "union"],
            ),
            (format!("__mocks__/{second}"), vec!["union"]),
            (
                module.to_owned(),
                vec!["constant", "dynamic", "forwarded", "literal", "union"],
            ),
            (unrelated.to_owned(), vec!["forwarded"]),
        ] {
            let mut args = framework_args(&root, framework);
            args.changed_file = vec![root.join(&changed)];
            let plan = no_mistakes_core::tests::plan::detailed_plan(&args).unwrap();
            let expected: Vec<_> = names
                .iter()
                .map(|name| format!("{name}-{suffix}"))
                .collect();
            assert_selected(
                &plan,
                &expected.iter().map(String::as_str).collect::<Vec<_>>(),
                &changed,
            );
            let warnings: Vec<_> = plan
                .warnings
                .iter()
                .filter(|warning| warning.r#type == "dynamic-resource-path")
                .collect();
            assert_eq!(
                warnings.len(),
                usize::from(changed != unrelated),
                "{changed}"
            );
            for warning in warnings {
                assert_eq!(warning.file, format!("dynamic-{suffix}"));
                assert!(warning.line.is_some());
            }
        }
    }
}

#[test]
fn manual_mock_paths_require_runner_identity_through_local_exports() {
    let source = RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/test-plan/manual-binding",
    );
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let mut args = framework_args(&root, TestFramework::Vitest);
    args.changed_file = vec![root.join("__mocks__/clock.ts")];
    let plan = no_mistakes_core::tests::plan::detailed_plan(&args).unwrap();
    assert_selected(&plan, &["named.test.ts"], "only the imported runner");
    assert!(plan.warnings.is_empty(), "{:?}", plan.warnings);
}

#[test]
fn manual_mock_paths_preserve_partial_evidence_and_warn_per_line() {
    let source = RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/test-plan/manual-partial",
    );
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let mixed = [("mixed.test.cjs", 2), ("nested.test.cjs", 2)];
    let wrapped = [("helper.ts", 2), ("helper.ts", 3)];
    for (framework, changed, selected, expected) in [
        (
            TestFramework::Jest,
            "__mocks__/leaf.cjs",
            vec!["mixed.test.cjs", "nested.test.cjs"],
            mixed.as_slice(),
        ),
        (
            TestFramework::Jest,
            "__mocks__/other.cjs",
            vec!["nested.test.cjs"],
            &mixed,
        ),
        (
            TestFramework::Vitest,
            "__mocks__/clock.ts",
            vec!["alias.test.ts", "star.test.ts"],
            &wrapped,
        ),
        (
            TestFramework::Vitest,
            "clock.ts",
            vec![
                "alias.test.ts",
                "ordinary.test.ts",
                "star.test.ts",
                "wrapped.test.ts",
            ],
            &wrapped,
        ),
        (TestFramework::Jest, "README.md", vec![], &[]),
        (TestFramework::Vitest, "unrelated.ts", vec![], &[]),
    ] {
        let mut args = framework_args(&root, framework);
        args.changed_file = vec![root.join(changed)];
        let plan = no_mistakes_core::tests::plan::detailed_plan(&args).unwrap();
        assert_selected(&plan, &selected, changed);
        let mut warnings: Vec<_> = plan
            .warnings
            .iter()
            .filter(|w| w.r#type == "dynamic-resource-path")
            .map(|w| (w.file.as_str(), w.line.unwrap()))
            .collect();
        warnings.sort_unstable();
        assert_eq!(warnings, expected, "{changed}");
    }
}

#[test]
fn manual_runner_aliases_and_competing_stars() {
    for (project, changed, selected, warnings) in [
        (
            "manual-runners",
            "__mocks__/clock.ts",
            vec![
                "chain.test.ts",
                "forwarded.test.ts",
                "local.test.ts",
                "stars.test.ts",
            ],
            vec!["ambiguous.test.ts", "wrapped.test.ts"],
        ),
        ("manual-runners", "__mocks__/other.ts", vec![], vec![]),
        (
            "runner-control",
            "clock.ts",
            vec!["control.test.ts"],
            vec![],
        ),
    ] {
        let source = RepoPath::resolve_os_path(
            Path::new(env!("CARGO_MANIFEST_DIR")),
            &format!("../../fixtures/test-plan/{project}"),
        );
        let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
        let root = fixture.path().canonicalize().unwrap();
        let mut args = framework_args(&root, TestFramework::Vitest);
        args.changed_file = vec![root.join(changed)];
        let plan = no_mistakes_core::tests::plan::detailed_plan(&args).unwrap();
        assert_selected(&plan, &selected, changed);
        let mut actual: Vec<_> = plan
            .warnings
            .iter()
            .filter(|w| w.r#type == "dynamic-resource-path")
            .map(|w| {
                assert!(w.message.contains("runner"), "{w:?}");
                w.file.as_str()
            })
            .collect();
        actual.sort_unstable();
        assert_eq!(actual, warnings, "{changed}");
    }
}
