use super::grouped_execution_targets;
use crate::codebase::test_discovery::TestExecutionTarget;
use crate::tests::{
    Confidence, PlanIncompleteness, PlanIncompletenessKind, SelectedTest, TestPlan, Warning,
};

fn target(runner: &str, project: Option<&str>, base: &[&str]) -> TestExecutionTarget {
    TestExecutionTarget {
        cwd: None,
        runner: runner.to_string(),
        config: None,
        workspace: false,
        project: project.map(str::to_string),
        base_command: base.iter().map(|s| (*s).to_string()).collect(),
        runner_args: Vec::new(),
    }
}

fn warning(kind: &str, file: &str) -> Warning {
    Warning {
        r#type: kind.to_string(),
        message: format!("{kind} for {file}"),
        file: file.to_string(),
        line: None,
    }
}

#[test]
fn finish_marks_missing_dependency_baselines_once_and_keeps_other_warnings() {
    let mut plan = TestPlan {
        warnings: vec![
            warning("package-manifest-no-baseline", "tooling/package.json"),
            warning("lockfile-no-baseline", "pnpm-lock.yaml"),
            warning("package-manifest-no-baseline", "package.json"),
            warning("package-manifest-no-baseline", "package.json"),
            warning("dynamic-import", "app/app.test.ts"),
        ],
        ..Default::default()
    };
    plan.finish(true, &[]);

    assert_eq!(
        plan.incomplete,
        vec![PlanIncompleteness {
            kind: PlanIncompletenessKind::DependencyBaselineMissing,
            files: vec![
                "package.json".to_string(),
                "pnpm-lock.yaml".to_string(),
                "tooling/package.json".to_string(),
            ],
        }]
    );
    assert_eq!(plan.warnings.len(), 5);
    let comment = plan.comment.as_deref().expect("comment");
    assert!(comment.contains("dependency-baseline-missing"));
    assert!(comment.contains("`package.json`"));
    assert!(comment.contains("`--base <pre-change revision>`"));
    let json = serde_json::to_value(&plan).unwrap();
    assert_eq!(json["incomplete"][0]["kind"], "dependency-baseline-missing");
    assert_eq!(
        json["fallback_triggered"], false,
        "the marker must not flip fallback"
    );

    plan.finish(false, &[]);
    assert_eq!(plan.incomplete.len(), 1);
    // `finish(None)` does not regenerate or clear a comment from an earlier pass.
    assert!(plan
        .comment
        .as_deref()
        .is_some_and(|comment| { comment.contains("dependency-baseline-missing") }));
}

#[test]
fn finish_clears_a_stale_incomplete_marker_when_baselines_are_present() {
    let mut plan = TestPlan {
        incomplete: vec![PlanIncompleteness {
            kind: PlanIncompletenessKind::DependencyBaselineMissing,
            files: vec!["package.json".to_string()],
        }],
        warnings: vec![warning("package-dependency-untraceable", "package.json")],
        ..Default::default()
    };
    plan.finish(false, &[]);
    assert!(plan.incomplete.is_empty(), "{plan:#?}");
    let json = serde_json::to_value(&plan).unwrap();
    assert!(json.get("incomplete").is_none(), "{json}");
}

fn selected(file: &str, targets: Vec<TestExecutionTarget>) -> SelectedTest {
    SelectedTest {
        kind: None,
        native_scope: Default::default(),
        test_file: file.to_string(),
        confidence: Confidence::High,
        reasons: Vec::new(),
        targets,
    }
}

/// unittest-style `tests.py` and pytest files in the same package share a
/// runner/config/project tuple but must not collapse onto the first
/// `base_command`.
#[test]
fn mixed_python_runners_keep_separate_execution_targets() {
    let groups = grouped_execution_targets(
        &[
            selected(
                "pkg/tests.py",
                vec![target("python", Some("pkg"), &["python", "-m", "unittest"])],
            ),
            selected(
                "pkg/test_foo.py",
                vec![target("python", Some("pkg"), &["pytest"])],
            ),
        ],
        &[],
    );

    assert_eq!(groups.len(), 2);
    let mut commands: Vec<_> = groups.into_iter().map(|group| group.base_command).collect();
    commands.sort();
    assert_eq!(
        commands,
        vec![
            vec!["pytest".to_string()],
            vec![
                "python".to_string(),
                "-m".to_string(),
                "unittest".to_string()
            ],
        ]
    );
}

#[test]
fn nested_package_relative_runner_args_are_stripped_when_grouping() {
    let mut dart = target(
        "dart",
        None,
        &["dart", "pub", "--directory", "packages/app", "run", "test"],
    );
    dart.runner_args = vec!["test/user_test.dart".into()];
    dart.config = Some("packages/app".into());
    let groups = grouped_execution_targets(
        &[selected("packages/app/test/user_test.dart", vec![dart])],
        &[],
    );
    assert_eq!(groups.len(), 1);
    assert!(groups[0].runner_args.is_empty());
    assert_eq!(
        groups[0].test_files,
        vec!["packages/app/test/user_test.dart".to_string()]
    );
}

#[test]
fn path_prefixes_split_and_name_execution_targets() {
    let groups = grouped_execution_targets(
        &[
            selected(
                "swift-clients/core/Tests/A.swift",
                vec![target("swift", None, &["swift", "test"])],
            ),
            selected(
                "swift-clients/ui/Tests/B.swift",
                vec![target("swift", None, &["swift", "test"])],
            ),
        ],
        &["swift-clients/core".into(), "swift-clients/ui".into()],
    );
    assert_eq!(groups.len(), 2);
    let mut names: Vec<_> = groups.into_iter().map(|group| group.name).collect();
    names.sort();
    assert_eq!(
        names,
        vec![
            Some("swift-clients/core".into()),
            Some("swift-clients/ui".into())
        ]
    );
}

#[test]
fn path_prefixes_name_only_swift_execution_targets() {
    let groups = grouped_execution_targets(
        &[selected(
            "swift-clients/core/web.test.ts",
            vec![target("vitest", None, &["vitest", "run"])],
        )],
        &["swift-clients/core".into()],
    );
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].name, None);
}

#[test]
fn distinct_selector_arguments_keep_execution_targets_separate() {
    let mut cargo_a = target("cargo", Some("app"), &["cargo", "test"]);
    cargo_a.runner_args = vec!["-p".into(), "app".into(), "--test".into(), "a".into()];
    let mut cargo_b = cargo_a.clone();
    cargo_b.runner_args[3] = "b".into();
    let mut swift_a = target("swift", Some("swift"), &["swift", "test"]);
    swift_a.runner_args = vec!["--filter".into(), "AlphaTests".into()];
    let mut swift_b = swift_a.clone();
    swift_b.runner_args[1] = "BetaTests".into();

    let groups = grouped_execution_targets(
        &[
            selected("tests/a.rs", vec![cargo_a]),
            selected("tests/b.rs", vec![cargo_b]),
            selected("Tests/Alpha.swift", vec![swift_a]),
            selected("Tests/Beta.swift", vec![swift_b]),
        ],
        &[],
    );

    assert_eq!(groups.len(), 4);
    assert!(groups.iter().any(|group| {
        group.runner == "cargo"
            && group.runner_args == ["-p", "app", "--test", "a"]
            && group.test_files == ["tests/a.rs"]
    }));
    assert!(groups.iter().any(|group| {
        group.runner == "cargo"
            && group.runner_args == ["-p", "app", "--test", "b"]
            && group.test_files == ["tests/b.rs"]
    }));
    assert!(groups.iter().any(|group| {
        group.runner == "swift"
            && group.runner_args == ["--filter", "AlphaTests"]
            && group.test_files == ["Tests/Alpha.swift"]
    }));
    assert!(groups.iter().any(|group| {
        group.runner == "swift"
            && group.runner_args == ["--filter", "BetaTests"]
            && group.test_files == ["Tests/Beta.swift"]
    }));
}

#[test]
fn identical_selector_arguments_still_combine_execution_targets() {
    let mut swift_a = target("swift", Some("swift"), &["swift", "test"]);
    swift_a.runner_args = vec!["--filter".into(), "SharedTests".into()];
    let swift_b = swift_a.clone();

    let groups = grouped_execution_targets(
        &[
            selected("Tests/SharedA.swift", vec![swift_a]),
            selected("Tests/SharedB.swift", vec![swift_b]),
        ],
        &[],
    );

    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].runner_args, ["--filter", "SharedTests"]);
    assert_eq!(
        groups[0].test_files,
        ["Tests/SharedA.swift", "Tests/SharedB.swift"]
    );
}

#[test]
fn playwright_regex_escaped_file_arguments_group_into_one_execution_target() {
    let mut pw_a = target("playwright", None, &["playwright", "test"]);
    pw_a.config = Some("playwright.config.ts".into());
    pw_a.runner_args = vec![
        "--config".into(),
        "playwright.config.ts".into(),
        r"e2e/a\.spec\.ts".into(),
    ];
    let mut pw_b = pw_a.clone();
    pw_b.runner_args[2] = r"e2e/b\.spec\.ts".into();

    let groups = grouped_execution_targets(
        &[
            selected("e2e/a.spec.ts", vec![pw_a]),
            selected("e2e/b.spec.ts", vec![pw_b]),
        ],
        &[],
    );

    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].runner_args, ["--config", "playwright.config.ts"]);
    assert_eq!(groups[0].test_files, ["e2e/a.spec.ts", "e2e/b.spec.ts"]);
}

#[test]
fn linked_vitest_target_groups_into_one_execution_target_with_linked_test_file() {
    let mut vitest = target("vitest", None, &["vitest"]);
    vitest.config = Some("vitest.config.ts".into());
    vitest.runner_args = vec![
        "--config".into(),
        "vitest.config.ts".into(),
        "packages/linked/src/index.test.ts".into(),
    ];

    let groups =
        grouped_execution_targets(&[selected("real-b/src/index.test.ts", vec![vitest])], &[]);

    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].runner_args, ["--config", "vitest.config.ts"]);
    assert_eq!(groups[0].test_files, ["packages/linked/src/index.test.ts"]);
}

#[test]
fn go_execution_targets_keep_package_runner_args_per_package() {
    let mut alpha_one = target("go", None, &["go", "test"]);
    alpha_one.config = Some(".".into());
    alpha_one.runner_args = vec!["./pkg/alpha".into()];
    let alpha_two = alpha_one.clone();
    let mut beta = alpha_one.clone();
    beta.runner_args = vec!["./pkg/beta".into()];

    let groups = grouped_execution_targets(
        &[
            selected("pkg/alpha/one_test.go", vec![alpha_one]),
            selected("pkg/alpha/two_test.go", vec![alpha_two]),
            selected("pkg/beta/beta_test.go", vec![beta]),
        ],
        &[],
    );

    assert_eq!(groups.len(), 2, "{groups:#?}");
    assert_eq!(groups[0].runner_args, ["./pkg/alpha"]);
    assert_eq!(
        groups[0].test_files,
        ["pkg/alpha/one_test.go", "pkg/alpha/two_test.go"]
    );
    assert_eq!(groups[1].runner_args, ["./pkg/beta"]);
    assert_eq!(groups[1].test_files, ["pkg/beta/beta_test.go"]);
}
