use no_mistakes_core::test_support::materialize_saved_fixture;
use no_mistakes_core::tests::targets_commands::commands_for_plan;
use no_mistakes_core::tests::{PlanArgs, TestFramework};
use std::path::{Path, PathBuf};

fn plan(root: &Path, changed: &str) -> no_mistakes_core::tests::TestPlan {
    no_mistakes_test_plan::plan::generate_plan(&plan_args(root, changed)).unwrap()
}

fn plan_args(root: &Path, changed: &str) -> PlanArgs {
    PlanArgs {
        framework: Some(TestFramework::Swift),
        root: root.to_path_buf(),
        config: None,
        tsconfig: None,
        base: None,
        head: None,
        from_git_diff: None,
        changed_file: vec![root.join(changed)],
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
        global_config_fallback: Some(false),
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

/// The saved package list puts `clients/core` first. Core-extra tests must
/// still render the longer package, not core's runner override.
#[test]
fn swift_prefix_package_renders_the_longer_package_path() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/swift-prefix-packages");
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let plan = plan(
        &root,
        "clients/core-extra/Tests/ExtraTests/ExtraTests.swift",
    );
    let commands = commands_for_plan(&plan);

    assert!(
        commands
            .iter()
            .any(|command| { command.contains("swift test --package-path clients/core-extra") }),
        "{commands:#?}\n{plan:#?}"
    );
    assert!(
        !commands.iter().any(|command| {
            command.contains("/opt/core-only-swift")
                || command.contains("--package-path clients/core ")
                || command.ends_with("--package-path clients/core")
        }),
        "{commands:#?}\n{plan:#?}"
    );
}

#[test]
fn swift_resource_selects_only_the_declaring_test_target() {
    let source =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/swift-resources");
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    for (input, expected) in [
        (
            "Tests/InkTests/shade.txt",
            "Tests/InkTests/ShadeTests.swift",
        ),
        (
            "Tests/PaperTests/Samples/size.txt",
            "Tests/PaperTests/PaperTests.swift",
        ),
    ] {
        let plan = plan(&root, input);
        assert_eq!(plan.selected_tests.len(), 1, "{plan:#?}");
        assert_eq!(plan.selected_tests[0].test_file, expected);
        assert!(plan.unaccounted_changed_files.is_empty(), "{plan:#?}");
    }
}

#[test]
fn swift_resource_exclusions_follow_merged_targets_and_copy_boundaries() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/swift-resource-exclusions");
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    no_mistakes_core::test_support::git_init(&root);
    no_mistakes_core::test_support::git_commit_all(&root, "Track resources before deletion");
    for (path, selected) in [
        ("Samples/Drafts/note.txt", false),
        ("Samples/unused.txt", false),
        ("Samples/Drafts/deleted.txt", false),
        ("Samples/shared.txt", true),
        ("Samples/deleted.txt", true),
        ("Raw/note.txt", true),
        ("Raw/Old/deleted.txt", true),
        ("Skip/deleted.txt", false),
    ] {
        let input = format!("Tests/InkTests/{path}");
        let mut args = plan_args(&root, &input);
        if path.ends_with("deleted.txt") {
            std::fs::remove_file(root.join(&input)).unwrap();
            no_mistakes_core::test_support::git_commit_all(&root, "Delete resource");
            args.changed_file.clear();
            args.base = Some("HEAD~1".into());
            args.head = Some("HEAD".into());
        }
        let result = no_mistakes_test_plan::plan::generate_plan(&args).unwrap();
        assert_eq!(result.changed_files, [input.as_str()]);
        let files: Vec<_> = result
            .selected_tests
            .iter()
            .map(|test| test.test_file.as_str())
            .collect();
        let expected = selected.then_some("Tests/InkTests/InkTests.swift");
        assert_eq!(files, expected.as_slice(), "{input}");
    }
}

fn assert_manual_resource_deletion(from_list: bool) {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/swift-resource-exclusions");
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    no_mistakes_core::test_support::git_init(&root);
    no_mistakes_core::test_support::git_commit_all(&root, "Track SwiftPM resource");
    let input = "Tests/InkTests/Samples/deleted.txt";
    std::fs::remove_file(root.join(input)).unwrap();
    let mut args = plan_args(&root, input);
    if from_list {
        args.changed_file.clear();
        args.changed_files = Some(root.join("changed-files.txt"));
    }
    let result = no_mistakes_test_plan::plan::generate_plan(&args).unwrap();
    assert_eq!(result.changed_files, [input]);
    assert_eq!(result.selected_tests.len(), 1);
    assert_eq!(
        result.selected_tests[0].test_file,
        "Tests/InkTests/InkTests.swift"
    );
}

#[test]
fn swift_resource_exclusions_changed_file_tracks_missing_input() {
    assert_manual_resource_deletion(false);
}

#[test]
fn swift_resource_exclusions_changed_files_tracks_missing_input() {
    assert_manual_resource_deletion(true);
}

#[test]
fn swift_direct_owner_tracks_deleted_resource_from_changed_file() {
    assert_direct_resource_owner(false);
}

#[test]
fn swift_direct_owner_tracks_deleted_resource_from_changed_files_list() {
    assert_direct_resource_owner(true);
}

fn assert_direct_resource_owner(from_list: bool) {
    let source =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/swift-resources");
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    no_mistakes_core::test_support::git_init(&root);
    no_mistakes_core::test_support::git_commit_all(&root, "Track copied SwiftPM resource");
    let input = "Tests/InkTests/shade.txt";
    std::fs::remove_file(root.join(input)).unwrap();
    let mut args = plan_args(&root, input);
    args.direct_test_owner = true;
    args.global_config_fallback = None;
    if from_list {
        args.changed_file.clear();
        args.changed_files = Some(root.join("changed-files.txt"));
    }
    let result = no_mistakes_test_plan::plan::generate_plan(&args).unwrap();
    assert_eq!(result.changed_files, [input]);
    assert_eq!(result.selected_tests.len(), 1);
    assert_eq!(
        result.selected_tests[0].test_file,
        "Tests/InkTests/ShadeTests.swift"
    );
}
