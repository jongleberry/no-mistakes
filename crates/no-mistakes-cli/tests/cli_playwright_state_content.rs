// no-mistakes-disable-file test-correspondence: CLI subprocess exercises the compiled planner
use crate::common::{fixture, run, stdout};
use serde_json::Value;

fn check(input: &[&str], fallback: bool) {
    let root = fixture("playwright-state-content");
    let mut args = vec!["tests"];
    if input[0] == "plan" {
        args.extend(input);
    } else {
        args.extend(["plan", "playwright", "--full-suite-threshold", "off"]);
        args.extend(input);
    }
    args.extend(["--root", root.to_str().unwrap(), "--format", "json"]);
    let output = run(&args);
    assert!(output.status.success(), "{args:?}: {output:?}");
    let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(plan["fallback_triggered"], fallback, "{args:?}: {plan}");
    let warning = plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["type"] == "playwright-storage-state-unresolved")
        .unwrap_or_else(|| panic!("{args:?}: {plan}"));
    let message = warning["message"].as_str().unwrap();
    assert!(message.contains("Cannot determine the Playwright storageState path"));
    assert!(message.contains("use.storageState"));
    if !fallback {
        assert!(plan["fallback_reason"].is_null());
        assert!(!message.contains("full suite"));
        assert!(!String::from_utf8_lossy(&output.stderr).contains("full suite"));
    }
}

#[test]
fn storage_state_content_checks_only_top_level_keys() {
    for file in [
        "api/schema.json",
        "array.json",
        "session",
        "launch",
        "Dockerfile",
    ] {
        check(&["--changed-file", file], false);
    }
    for file in [
        "cookies.json",
        "credentials.json",
        "origins.json",
        "auth",
        "broken.json",
        "missing.json",
    ] {
        check(&["--changed-file", file], true);
    }
    check(
        &["--changed-file", "array.json", "--changed-file", "auth"],
        true,
    );
}

#[test]
fn storage_state_content_retains_deletions_and_removed_keys() {
    let root = fixture("playwright-state-content");
    for (file, fallback) in [
        ("title.diff", false),
        ("launch.diff", false),
        ("replaced.diff", true),
        ("delete.diff", true),
        ("cookies.diff", true),
        ("credentials.diff", true),
        ("origins.diff", true),
    ] {
        check(&["--diff", root.join(file).to_str().unwrap()], fallback);
    }
}

#[test]
fn storage_state_content_checks_both_diff_endpoints() {
    let root = fixture("playwright-state-content");
    // The remove-cookies fixtures keep the key on a context line while moving it
    // inside `nested`.
    for (file, fallback) in [
        ("nested-cookies-removal.diff", false),
        ("add-cookies-before.diff", true),
        ("add-cookies-after.diff", true),
        ("remove-cookies-before.diff", true),
        ("remove-cookies-after.diff", true),
        ("stale-cookies.diff", true),
    ] {
        check(&["--diff", root.join(file).to_str().unwrap()], fallback);
    }
}

#[test]
fn storage_state_content_applies_to_entrypoints_and_generic_plans() {
    for (file, fallback) in [("api/schema.json", false), ("cookies.json", true)] {
        check(&["--entrypoint", file], fallback);
        check(&["plan", "--changed-file", file], fallback);
    }
}
