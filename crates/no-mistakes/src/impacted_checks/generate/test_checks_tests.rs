use super::{append_test_checks, append_test_checks_with_budget};
use crate::tests::{Confidence, SelectedTest, TestPlan};
use no_mistakes::codebase::test_discovery::TestExecutionTarget;
use std::collections::BTreeSet;

fn target(runner: &str, base: &[&str], args: &[&str]) -> TestExecutionTarget {
    TestExecutionTarget {
        runner: runner.into(),
        config: None,
        workspace: false,
        project: None,
        base_command: base.iter().map(|s| (*s).into()).collect(),
        runner_args: args.iter().map(|s| (*s).into()).collect(),
    }
}

fn plan_with_targets(entries: Vec<(&str, TestExecutionTarget)>) -> TestPlan {
    let mut plan = TestPlan::default();
    for (file, t) in entries {
        plan.selected_tests.push(SelectedTest {
            kind: None,
            test_file: file.to_string(),
            confidence: Confidence::High,
            reasons: Vec::new(),
            targets: vec![t],
        });
    }
    plan
}

#[test]
fn php_targets_keep_one_invocation_per_file() {
    let plan = plan_with_targets(vec![
        (
            "tests/SomeJobTest.php",
            target("php", &["phpunit"], &["tests/SomeJobTest.php"]),
        ),
        (
            "tests/UserControllerTest.php",
            target("php", &["phpunit"], &["tests/UserControllerTest.php"]),
        ),
        (
            "app/tests/FeatureTest.php",
            target(
                "php",
                &["php", "artisan", "test"],
                &["app/tests/FeatureTest.php"],
            ),
        ),
    ]);

    let mut checks = Vec::new();
    append_test_checks(&mut checks, &plan);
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
    let plan = plan_with_targets(
        files
            .iter()
            .map(|&file| {
                let mut t = target("vitest", &["vitest"], &["--project", "unit", file]);
                t.project = Some("unit".into());
                (file, t)
            })
            .collect(),
    );

    let mut checks = Vec::new();
    append_test_checks_with_budget(&mut checks, &plan, 75);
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
    let plan = plan_with_targets(vec![
        (
            "pkgA/tests/test_a.py",
            target("python", &["pytest"], &["pkgA/tests/test_a.py"]),
        ),
        (
            "pkgB/tests/test_b.py",
            target("python", &["pytest"], &["pkgB/tests/test_b.py"]),
        ),
        (
            "tests/integration/test_users.py",
            target("python", &["pytest"], &["tests/integration/test_users.py"]),
        ),
        (
            "tests/unit/test_users.py",
            target("python", &["pytest"], &["tests/unit/test_users.py"]),
        ),
    ]);

    let mut checks = Vec::new();
    append_test_checks(&mut checks, &plan);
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
    let plan = plan_with_targets(vec![
        (
            "Tests/A.swift",
            target(
                "swift",
                &["swift", "test"],
                &["--package-path", ".", "--filter", "Tests"],
            ),
        ),
        (
            "Specs/B.swift",
            target(
                "swift",
                &["swift", "test"],
                &["--package-path", ".", "--filter", "Specs"],
            ),
        ),
        (
            "Tests/C.swift",
            target(
                "swift",
                &["swift", "test"],
                &["--package-path", ".", "--filter", "Tests"],
            ),
        ),
    ]);

    let mut checks = Vec::new();
    append_test_checks(&mut checks, &plan);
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
