// no-mistakes-disable-file test-correspondence: CLI subprocess exercises the compiled binary
use crate::common::{run, stdout};
use serde_json::Value;
use std::path::PathBuf;

fn plan(fixture: &str, changed: &str) -> (Vec<String>, Option<String>) {
    plan_with(fixture, changed, &[])
}

fn plan_with(fixture: &str, changed: &str, narrowing: &[&str]) -> (Vec<String>, Option<String>) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/test-plan/cargo-workspace-plan")
        .join(fixture);
    let mut args = vec![
        "tests",
        "plan",
        "cargo",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        changed,
        "--format",
        "json",
    ];
    args.extend_from_slice(narrowing);
    let output = run(&args);
    assert!(output.status.success(), "{output:?}");
    let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let tests = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap().to_string())
        .collect();
    let reason = plan["fallback_reason"].as_str().map(str::to_string);
    (tests, reason)
}

const OWN_TESTS: &str = "did not trace to a Cargo test outside its own inline tests";
const BINARY: &str = "is used by a binary, and no integration test of its package was traced";

#[test]
fn inline_tests_alone_do_not_prove_the_users_of_a_source_file() {
    for (fixture, changed, test, why) in [
        ("inline-binary", "src/config.rs", "tests/cli.rs", OWN_TESTS),
        ("inline-binary-main-tests", "src/config.rs", "tests/cli.rs", BINARY),
        ("inline-impl", "src/client/requests.rs", "tests/url.rs", OWN_TESTS),
        ("inline-impl", "src/top.rs", "tests/url.rs", OWN_TESTS),
    ] {
        let (tests, reason) = plan(fixture, changed);
        assert!(tests.iter().any(|t| t == changed), "{fixture}: {tests:?}");
        assert!(tests.iter().any(|t| t == test), "{fixture}: {tests:?}");
        assert_eq!(reason, Some(format!("`{changed}` {why}")), "{fixture}");
    }
}

#[test]
fn a_reached_integration_test_keeps_the_plan_narrow() {
    let (tests, reason) = plan("inline-reached", "src/config.rs");
    assert_eq!(tests, ["src/config.rs", "tests/code.rs"]);
    assert_eq!(reason, None);
}

#[test]
fn a_binary_without_integration_tests_stays_narrow() {
    let (tests, reason) = plan("inline-binary-only", "src/config.rs");
    assert_eq!(tests, ["src/main.rs"]);
    assert_eq!(reason, None);
}

#[test]
fn a_file_nothing_re_exports_does_not_reach_users_of_the_re_exporting_file() {
    let (tests, reason) = plan("reexport", "parser/src/unexported.rs");
    assert!(tests.iter().all(|t| t.starts_with("parser/")), "{tests:?}");
    assert!(reason.is_some_and(|r| r.ends_with("did not trace to any specific Cargo test")));
}

#[test]
fn another_files_inline_tests_are_a_test_outside_the_changed_file() {
    let (tests, reason) = plan("inline-impl", "src/leaf.rs");
    assert_eq!(tests, ["src/leaf.rs", "src/user.rs"]);
    assert_eq!(reason, None);
}

#[test]
fn a_changed_test_file_is_its_own_proof() {
    let (tests, reason) = plan("inline-reached", "tests/name.rs");
    assert_eq!(tests, ["tests/name.rs"]);
    assert_eq!(reason, None);
}

#[test]
fn every_file_with_a_re_export_on_the_way_is_used() {
    for (changed, expected) in [
        (
            "parser/src/lib.rs",
            &[
                "area",
                "group",
                "module_alias",
                "parse",
                "reexport",
                "report",
                "separator",
                "version",
            ][..],
        ),
        // `lib.rs` imports each of these, so its own users come along.
        ("parser/src/shapes.rs", &["area", "version"]),
        ("parser/src/shapes/square.rs", &["area", "version"]),
        (
            "parser/src/v2.rs",
            &[
                "area",
                "module_alias",
                "parse",
                "reexport",
                "report",
                "separator",
                "version",
            ],
        ),
        ("parser/src/v3.rs", &["area", "group", "version"]),
        ("report/src/lib.rs", &["reexport", "report"]),
    ] {
        let (tests, reason) = plan("reexport", changed);
        let mut names: Vec<_> = tests
            .iter()
            .filter_map(|t| t.rsplit_once("tests/")?.1.strip_suffix(".rs"))
            .collect();
        names.sort_unstable();
        let mut expected = expected.to_vec();
        expected.sort_unstable();
        assert_eq!(names, expected, "{changed}");
        assert_eq!(reason, None, "{changed}");
    }
}

#[test]
fn widening_stays_inside_what_narrows_the_plan() {
    for narrowing in [
        ["--environment", "ci"],
        ["--include-glob", "src/**"],
        ["--limit-files", "1"],
    ] {
        let (tests, reason) = plan_with("inline-binary", "src/config.rs", &narrowing);
        assert_eq!(tests, ["src/config.rs"], "{narrowing:?}");
        assert_eq!(reason, Some(format!("`src/config.rs` {OWN_TESTS}")));
    }
}

#[test]
fn re_export_links_stay_inside_what_narrows_the_plan() {
    let config = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/test-plan/cargo-workspace-plan/reexport/parser-only.yml");
    for (narrowing, package, count) in [
        (["--config", config.to_str().unwrap()], "parser/", 6),
        (["--include-glob", "report/**"], "report/", 2),
    ] {
        let (tests, reason) = plan_with("reexport", "parser/src/lib.rs", &narrowing);
        assert_eq!(tests.len(), count, "{narrowing:?}: {tests:?}");
        assert!(tests.iter().all(|t| t.starts_with(package)), "{tests:?}");
        assert_eq!(reason, None);
    }
}
