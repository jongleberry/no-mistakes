use super::{append_test_checks, append_test_checks_with_budget};
use crate::types::{SelectedTestTarget, TestTarget};
use std::collections::BTreeSet;

struct OwnedTarget {
    file: String,
    runner: String,
    project: Option<String>,
    base_command: Vec<String>,
    runner_args: Vec<String>,
}

impl OwnedTarget {
    fn new(file: &str, runner: &str, base: &[&str], args: &[&str]) -> Self {
        Self {
            file: file.to_string(),
            runner: runner.to_string(),
            project: None,
            base_command: base.iter().map(|s| (*s).to_string()).collect(),
            runner_args: args.iter().map(|s| (*s).to_string()).collect(),
        }
    }

    fn as_selected(&self) -> SelectedTestTarget<'_> {
        SelectedTestTarget {
            cwd: None,
            test_file: &self.file,
            target: TestTarget {
                runner: &self.runner,
                config: None,
                project: self.project.as_deref(),
                base_command: &self.base_command,
                runner_args: &self.runner_args,
            },
        }
    }
}

#[test]
fn php_targets_keep_one_invocation_per_file() {
    let targets = [
        OwnedTarget::new(
            "tests/SomeJobTest.php",
            "php",
            &["phpunit"],
            &["tests/SomeJobTest.php"],
        ),
        OwnedTarget::new(
            "tests/UserControllerTest.php",
            "php",
            &["phpunit"],
            &["tests/UserControllerTest.php"],
        ),
        OwnedTarget::new(
            "app/tests/FeatureTest.php",
            "php",
            &["php", "artisan", "test"],
            &["app/tests/FeatureTest.php"],
        ),
    ];

    let mut checks = Vec::new();
    append_test_checks(&mut checks, targets.iter().map(OwnedTarget::as_selected));
    assert_eq!(checks.len(), 3, "{checks:#?}");
    assert_eq!(checks[0].command, ["phpunit", "tests/SomeJobTest.php"]);
    assert_eq!(checks[0].files, ["tests/SomeJobTest.php"]);
    assert_eq!(
        checks[1].command,
        ["phpunit", "tests/UserControllerTest.php"]
    );
    assert_eq!(checks[1].files, ["tests/UserControllerTest.php"]);
    assert_eq!(
        checks[2].command,
        ["php", "artisan", "test", "app/tests/FeatureTest.php"]
    );
}

#[test]
fn oversized_grouped_commands_split_into_bounded_batches() {
    let files = [
        "src/feature_alpha/first.test.ts",
        "src/feature_beta/second.test.ts",
        "src/feature_gamma/third.test.ts",
    ];
    let targets: Vec<OwnedTarget> = files
        .iter()
        .map(|&file| {
            let mut target =
                OwnedTarget::new(file, "vitest", &["vitest"], &["--project", "unit", file]);
            target.project = Some("unit".into());
            target
        })
        .collect();

    let mut checks = Vec::new();
    append_test_checks_with_budget(
        &mut checks,
        targets.iter().map(OwnedTarget::as_selected),
        75,
    );
    assert_eq!(checks.len(), 3, "{checks:#?}");
    let covered: BTreeSet<String> = checks
        .iter()
        .flat_map(|check| check.files.iter().cloned())
        .collect();
    assert_eq!(
        covered,
        files
            .iter()
            .map(|s| (*s).to_string())
            .collect::<BTreeSet<_>>()
    );
    for check in &checks {
        assert_eq!(check.files.len(), 1);
        assert_eq!(
            check.command.last().map(String::as_str),
            Some(check.files[0].as_str())
        );
    }
}

#[test]
fn python_targets_keep_one_invocation_per_file() {
    let targets = [
        OwnedTarget::new(
            "pkgA/tests/test_a.py",
            "python",
            &["pytest"],
            &["pkgA/tests/test_a.py"],
        ),
        OwnedTarget::new(
            "pkgB/tests/test_b.py",
            "python",
            &["pytest"],
            &["pkgB/tests/test_b.py"],
        ),
        OwnedTarget::new(
            "tests/integration/test_users.py",
            "python",
            &["pytest"],
            &["tests/integration/test_users.py"],
        ),
        OwnedTarget::new(
            "tests/unit/test_users.py",
            "python",
            &["pytest"],
            &["tests/unit/test_users.py"],
        ),
    ];

    let mut checks = Vec::new();
    append_test_checks(&mut checks, targets.iter().map(OwnedTarget::as_selected));
    assert_eq!(checks.len(), 4, "{checks:#?}");
    assert_eq!(checks[0].command, ["pytest", "pkgA/tests/test_a.py"]);
    assert_eq!(checks[1].command, ["pytest", "pkgB/tests/test_b.py"]);
    assert_eq!(
        checks[2].command,
        ["pytest", "tests/integration/test_users.py"]
    );
    assert_eq!(checks[3].command, ["pytest", "tests/unit/test_users.py"]);
}

#[test]
fn swift_targets_keep_filter_values_and_deduplicate_identical_commands() {
    let targets = [
        OwnedTarget::new(
            "Tests/A.swift",
            "swift",
            &["swift", "test"],
            &["--package-path", ".", "--filter", "Tests"],
        ),
        OwnedTarget::new(
            "Specs/B.swift",
            "swift",
            &["swift", "test"],
            &["--package-path", ".", "--filter", "Specs"],
        ),
        OwnedTarget::new(
            "Tests/C.swift",
            "swift",
            &["swift", "test"],
            &["--package-path", ".", "--filter", "Tests"],
        ),
    ];

    let mut checks = Vec::new();
    append_test_checks(&mut checks, targets.iter().map(OwnedTarget::as_selected));
    assert_eq!(checks.len(), 2, "{checks:#?}");
    assert_eq!(
        checks[0].command,
        ["swift", "test", "--package-path", ".", "--filter", "Specs"]
    );
    assert_eq!(checks[0].files, ["Specs/B.swift"]);
    assert_eq!(
        checks[1].command,
        ["swift", "test", "--package-path", ".", "--filter", "Tests"]
    );
    assert_eq!(checks[1].files, ["Tests/A.swift", "Tests/C.swift"]);
}

#[test]
fn playwright_filters_precede_each_project_even_when_batched() {
    let mut targets = Vec::new();
    for project in ["chrome", "webkit"] {
        for (file, filter) in [("a.spec.ts", r"a\.spec\.ts"), ("b.spec.ts", r"b\.spec\.ts")] {
            let mut target = OwnedTarget::new(
                file,
                "playwright",
                &["playwright", "test"],
                &[filter, "--project", project],
            );
            target.project = Some(project.into());
            targets.push(target);
        }
    }
    let mut checks = Vec::new();
    append_test_checks(&mut checks, targets.iter().map(OwnedTarget::as_selected));
    assert_eq!(checks.len(), 2);
    for (check, project) in checks.iter().zip(["chrome", "webkit"]) {
        assert_eq!(
            check.command,
            [
                "playwright",
                "test",
                r"a\.spec\.ts",
                r"b\.spec\.ts",
                "--project",
                project
            ]
        );
        assert_eq!(check.files, ["a.spec.ts", "b.spec.ts"]);
    }
}

#[test]
fn playwright_moves_trailing_filters_before_all_project_flags() {
    let files = [("one", "one"), ("two.spec.ts", r"/two\.spec\.ts$")];
    let targets = files.map(|(file, filter)| {
        OwnedTarget::new(
            file,
            "playwright",
            &["playwright", "test"],
            &["--project", "chrome", "--project", "webkit", filter],
        )
    });
    let mut checks = Vec::new();
    append_test_checks_with_budget(&mut checks, targets.iter().map(OwnedTarget::as_selected), 1);
    assert_eq!(checks.len(), 2);
    for (file, filter) in files {
        let check = checks.iter().find(|check| check.files == [file]).unwrap();
        assert_eq!(
            check.command,
            [
                "playwright",
                "test",
                filter,
                "--project",
                "chrome",
                "--project",
                "webkit"
            ]
        );
    }
}

#[test]
fn go_subfolder_module_targets_batch_packages_under_same_c_flag() {
    let targets = [
        OwnedTarget::new(
            "flow/root_test.go",
            "go",
            &["go", "-C", "flow", "test"],
            &["./."],
        ),
        OwnedTarget::new(
            "flow/activities/run_test.go",
            "go",
            &["go", "-C", "flow", "test"],
            &["./activities"],
        ),
        OwnedTarget::new(
            "flow/db/query_test.go",
            "go",
            &["go", "-C", "flow", "test"],
            &["./db"],
        ),
        OwnedTarget::new(
            "other/db/query_test.go",
            "go",
            &["go", "-C", "other", "test"],
            &["./db"],
        ),
        OwnedTarget::new(
            "flow/extra/extra_test.go",
            "go",
            &["go", "-C", "flow", "test"],
            &["-tags", "integration"],
        ),
    ];

    let mut checks = Vec::new();
    append_test_checks(&mut checks, targets.iter().map(OwnedTarget::as_selected));
    assert_eq!(checks.len(), 3, "{checks:#?}");
    assert_eq!(
        checks[0].command,
        ["go", "-C", "flow", "test", "./.", "./activities", "./db"]
    );
    assert_eq!(
        checks[0].files,
        [
            "flow/activities/run_test.go",
            "flow/db/query_test.go",
            "flow/root_test.go",
        ]
    );
    assert_eq!(
        checks[1].command,
        ["go", "-C", "flow", "test", "-tags", "integration"]
    );
    assert_eq!(checks[1].files, ["flow/extra/extra_test.go"]);
    assert_eq!(checks[2].command, ["go", "-C", "other", "test", "./db"]);
    assert_eq!(checks[2].files, ["other/db/query_test.go"]);
}
