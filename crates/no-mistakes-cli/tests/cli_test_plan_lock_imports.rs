// no-mistakes-disable-file test-correspondence: exercises the compiled CLI against saved Git revisions
use crate::{common, saved_fixture};
use serde_json::Value;
use std::process::Command;

fn upgrade(framework: &str, lock: &str, fallback: bool) -> Value {
    let fixture = saved_fixture::materialize("test-plan", "lock-imports");
    let root = fixture.path();
    if fallback {
        std::fs::copy(root.join("fallback.yml"), root.join(".no-mistakes.yml")).unwrap();
    }
    let changed = root.join(lock);
    let upgraded = root.join("upgraded");
    std::fs::rename(&changed, &upgraded).unwrap();
    std::fs::copy(root.join(format!("{lock}.base")), &changed).unwrap();
    for args in [
        &["init", "-q"][..],
        &["add", "."],
        &["commit", "-qm", "base"],
    ] {
        let output = Command::new("git")
            .arg("-C")
            .arg(root)
            .args([
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.invalid",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
    }
    std::fs::copy(upgraded, changed).unwrap();
    if framework == "checks" {
        let output = common::run(&[
            "impacted-checks",
            "--root",
            root.to_str().unwrap(),
            "--base",
            "HEAD",
            lock,
            "--format",
            "json",
        ]);
        assert!(output.status.success(), "{output:?}");
        return serde_json::from_slice(&output.stdout).unwrap();
    }
    let output = common::run(&[
        "tests",
        "plan",
        "--full-suite-threshold=off",
        framework,
        "--root",
        root.to_str().unwrap(),
        "--base",
        "HEAD",
        "--changed-file",
        lock,
        "--json",
    ]);
    assert!(output.status.success(), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

fn selected(plan: &Value) -> Vec<&str> {
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect()
}

#[test]
fn uv_imports_and_individual_gaps() {
    let plan = upgrade("python", "uv.lock", false);
    assert_eq!(
        selected(&plan),
        ["tests/test_quill.py", "tests/test_span.py"],
        "{plan}"
    );
    let warnings = plan["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 2, "{plan}");
    for name in ["lost-fern", "hidden-elm"] {
        assert!(
            warnings.iter().any(|w| {
                let message = w["message"].as_str().unwrap();
                message.contains(name)
                    && message.contains("Run the affected suite")
                    && message.contains("unaccountedChangedFilesFallback")
            }),
            "{plan}"
        );
    }
}

#[test]
fn poetry_imports() {
    let plan = upgrade("python", "poetry.lock", false);
    assert_eq!(selected(&plan), ["tests/test_quill.py"], "{plan}");
}

#[test]
fn composer_imports_through_setup() {
    let plan = upgrade("php", "composer.lock", false);
    assert_eq!(
        selected(&plan),
        [
            "tests/LegacyTest.php",
            "tests/LitTest.php",
            "tests/WickTest.php"
        ],
        "{plan}"
    );
}

#[test]
fn grouped_upgrade_honors_unaccounted_fallback() {
    let plan = upgrade("python", "uv.lock", true);
    assert_eq!(
        plan["selected_tests"].as_array().unwrap().len(),
        5,
        "{plan}"
    );
}

#[test]
fn mixed_project_checks_only_warn_for_missing_importers() {
    for (lock, expected, gaps) in [
        (
            "composer.lock",
            &[
                "tests/LegacyTest.php",
                "tests/LitTest.php",
                "tests/WickTest.php",
            ][..],
            0,
        ),
        (
            "uv.lock",
            &["tests/test_quill.py", "tests/test_span.py"][..],
            2,
        ),
    ] {
        let report = upgrade("checks", lock, false);
        let files: Vec<_> = report["checks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|check| check["files"][0].as_str().unwrap())
            .collect();
        assert_eq!(files, expected, "{report}");
        assert_eq!(
            report["warnings"].as_array().unwrap().len(),
            gaps,
            "{report}"
        );
    }
}
