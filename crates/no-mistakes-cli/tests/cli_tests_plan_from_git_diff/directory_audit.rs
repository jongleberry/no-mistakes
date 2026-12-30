use super::{copy_dir_all, fixture_dir, report, symlink, Value};

fn plan(case: &str, links: &[(&str, &str)], change: &[&str]) -> Value {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(
        &fixture_dir(&format!("linked-target/audit/{case}")),
        dir.path(),
    );
    for (name, target) in links {
        symlink(target, dir.path().join(name)).unwrap();
    }
    let runner = if matches!(case, "ruby" | "relative") {
        "rails"
    } else {
        "vitest"
    };
    report(
        dir.path(),
        &["tests", "plan", runner, "--full-suite-threshold", "off"],
        change,
    )
}

#[test]
fn relative_ruby_load() {
    let result = plan(
        "ruby",
        &[("shared_link", "shared")],
        &["--changed-file", "shared/price.rb"],
    );
    assert_eq!(
        result["selected_tests"][0]["test_file"], "apps/a/test/a_test.rb",
        "{result}"
    );
}

#[test]
fn skipped_target() {
    let result = plan("skip", &[("a", "real")], &["--diff", "change.diff"]);
    let mut selected: Vec<_> = result["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["test_file"].as_str().unwrap())
        .collect();
    selected.sort_unstable();
    assert_eq!(selected, ["direct.test.ts", "workflow.test.ts"], "{result}");
}

#[test]
fn visible_second_alias() {
    let result = plan(
        "hidden",
        &[(".a/.hidden", "../shared"), ("a/.hidden", "../shared")],
        &["--changed-file", "shared/value.ts"],
    );
    assert_eq!(
        result["selected_tests"][0]["test_file"], "glob.test.ts",
        "{result}"
    );
}

#[test]
fn expensive_trigger() {
    let result = plan(
        "limit",
        &[("a", "shared")],
        &["--changed-file", "shared/value.ts"],
    );
    assert_eq!(
        result["selected_tests"][0]["test_file"], "unit.test.ts",
        "{result}"
    );
    assert!(
        result["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|warning| {
                warning["type"] == "linked-trigger-unanalyzable"
                    && warning["message"].as_str().unwrap().contains("costly")
            }),
        "{result}"
    );
}

#[test]
fn parent_after_link() {
    let result = plan(
        "parent",
        &[("a", "dirlink/../target"), ("dirlink", "shared/subdir")],
        &["--changed-file", "target/value.ts"],
    );
    assert_eq!(result["selected_tests"], serde_json::json!([]), "{result}");
}

fn skipped_alias(case: &str, expected: &str, via: &str) {
    let result = plan(case, &[("a", "real")], &["--diff", "change.diff"]);
    let test = &result["selected_tests"][0];
    assert_eq!(test["test_file"], expected, "{result}");
    assert_eq!(test["reasons"][0]["via"][0], via, "{result}");
}

#[test]
fn skipped_alias_spawn() {
    skipped_alias("spawn", "spawn.test.ts", "process");
}

#[test]
fn skipped_alias_ruby() {
    skipped_alias("relative", "test/load_test.rb", "ruby");
}

#[test]
fn skipped_alias_setup() {
    skipped_alias("setup", "unit.test.ts", "vitest-setup");
}
