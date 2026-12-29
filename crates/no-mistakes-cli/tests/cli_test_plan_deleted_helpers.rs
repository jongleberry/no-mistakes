// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{fixture, run, stdout};
use serde_json::Value;

fn plan_diff(framework: &str, subdir: &str, diff: &str) -> Value {
    let root = fixture("lang-deleted-test-helpers").join(subdir);
    plan_diff_in(framework, &root, diff, &[])
}

fn plan_diff_in(framework: &str, root: &std::path::Path, diff: &str, extra: &[&str]) -> Value {
    let diff_path = root.join(diff);
    let mut args = vec![
        "tests",
        "plan", "--full-suite-threshold=off",
        framework,
        "--root",
        root.to_str().unwrap(),
        "--diff",
        diff_path.to_str().unwrap(),
        "--format",
        "json",
    ];
    args.extend_from_slice(extra);
    let output = run(&args);
    assert!(
        output.status.success(),
        "{framework}/{diff}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn selected(plan: &Value) -> Vec<&str> {
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["test_file"].as_str().unwrap())
        .collect()
}

fn has_deleted_warning(plan: &Value, expected_file: &str) -> bool {
    plan["warnings"].as_array().unwrap().iter().any(|warning| {
        warning["type"] == "untraced-deleted-file" && warning["file"] == expected_file
    })
}

fn assert_helper_fallback(framework: &str, subdir: &str, diff: &str, deleted: &str, test: &str) {
    let plan = plan_diff(framework, subdir, diff);
    assert_eq!(plan["fallback_triggered"], true, "{framework}: {plan:#}");
    assert_eq!(selected(&plan), vec![test], "{framework}: {plan:#}");
    assert!(
        plan.get("unaccounted_changed_files")
            .and_then(Value::as_array)
            .is_none_or(Vec::is_empty),
        "{framework}: {plan:#}"
    );
    assert!(
        has_deleted_warning(&plan, deleted),
        "{framework}: expected deleted-file warning for {deleted}: {plan:#}"
    );
}

fn assert_deleted_test_clean(framework: &str, subdir: &str, diff: &str) {
    let plan = plan_diff(framework, subdir, diff);
    assert_eq!(plan["fallback_triggered"], false, "{framework}: {plan:#}");
    assert!(selected(&plan).is_empty(), "{framework}: {plan:#}");
    assert!(
        plan["warnings"].as_array().unwrap().is_empty(),
        "{framework}: {plan:#}"
    );
}

#[test]
fn deleted_nested_and_root_helpers_trigger_package_fallback_and_warn() {
    let nested = [
        (
            "php",
            "php-nested",
            "delete-helper.diff",
            "bakery/tests/Support/LoafFactory.php",
            "bakery/tests/Unit/LoafTest.php",
        ),
        (
            "java",
            "java-nested",
            "delete-helper.diff",
            "bakery/src/test/java/com/bakery/support/LoafFactory.java",
            "bakery/src/test/java/com/bakery/LoafTest.java",
        ),
        (
            "kotlin",
            "kotlin-nested",
            "delete-helper.diff",
            "bakery/src/test/kotlin/com/bakery/support/LoafFactory.kt",
            "bakery/src/test/kotlin/com/bakery/LoafTest.kt",
        ),
        (
            "elixir",
            "elixir-nested",
            "delete-helper.diff",
            "bakery/test/support/loaf_factory.ex",
            "bakery/test/bakery/loaf_test.exs",
        ),
        (
            "elixir",
            "elixir-nested",
            "delete-helper-exs.diff",
            "bakery/test/support/loaf_factory.exs",
            "bakery/test/bakery/loaf_test.exs",
        ),
        (
            "dart",
            "dart-nested",
            "delete-helper.diff",
            "bakery/test/support/loaf_factory.dart",
            "bakery/test/loaf_test.dart",
        ),
    ];
    for (framework, subdir, diff, deleted, test) in nested {
        assert_helper_fallback(framework, subdir, diff, deleted, test);
    }

    let rooted = [
        (
            "php",
            "php-root",
            "delete-helper.diff",
            "tests/Support/LoafFactory.php",
            "tests/Unit/LoafTest.php",
        ),
        (
            "java",
            "java-root",
            "delete-helper.diff",
            "src/test/java/com/bakery/support/LoafFactory.java",
            "src/test/java/com/bakery/LoafTest.java",
        ),
        (
            "kotlin",
            "kotlin-root",
            "delete-helper.diff",
            "src/test/kotlin/com/bakery/support/LoafFactory.kt",
            "src/test/kotlin/com/bakery/LoafTest.kt",
        ),
        (
            "elixir",
            "elixir-root",
            "delete-helper.diff",
            "test/support/loaf_factory.ex",
            "test/bakery/loaf_test.exs",
        ),
        (
            "elixir",
            "elixir-root",
            "delete-helper-exs.diff",
            "test/support/loaf_factory.exs",
            "test/bakery/loaf_test.exs",
        ),
        (
            "dart",
            "dart-root",
            "delete-helper.diff",
            "test/support/loaf_factory.dart",
            "test/loaf_test.dart",
        ),
    ];
    for (framework, subdir, diff, deleted, test) in rooted {
        assert_helper_fallback(framework, subdir, diff, deleted, test);
    }
}

#[test]
fn deleted_runner_collected_tests_do_not_trigger_fallback_or_warn() {
    let cases = [
        ("php", "php-nested", "delete-test.diff"),
        ("php", "php-root", "delete-test.diff"),
        ("java", "java-nested", "delete-test.diff"),
        ("java", "java-nested", "delete-tests-plural.diff"),
        ("java", "java-nested", "delete-it.diff"),
        ("java", "java-root", "delete-test.diff"),
        ("kotlin", "kotlin-nested", "delete-test.diff"),
        ("kotlin", "kotlin-nested", "delete-tests-plural.diff"),
        ("kotlin", "kotlin-nested", "delete-it.diff"),
        ("kotlin", "kotlin-root", "delete-test.diff"),
        ("elixir", "elixir-nested", "delete-test.diff"),
        ("elixir", "elixir-root", "delete-test.diff"),
        ("dart", "dart-nested", "delete-test.diff"),
        ("dart", "dart-root", "delete-test.diff"),
    ];
    for (framework, subdir, diff) in cases {
        assert_deleted_test_clean(framework, subdir, diff);
    }
}

#[test]
fn deleted_helper_in_untested_package_warns_in_json_and_paths_stderr() {
    let cases = [
        ("php", "php-nested", "empty/tests/Support/EmptyFactory.php"),
        (
            "java",
            "java-nested",
            "empty/src/test/java/com/empty/support/EmptyFactory.java",
        ),
        (
            "kotlin",
            "kotlin-nested",
            "empty/src/test/kotlin/com/empty/support/EmptyFactory.kt",
        ),
        (
            "elixir",
            "elixir-nested",
            "empty/test/support/empty_factory.ex",
        ),
        (
            "dart",
            "dart-nested",
            "empty/test/support/empty_factory.dart",
        ),
    ];
    for (framework, subdir, deleted) in cases {
        let plan = plan_diff(framework, subdir, "delete-untested-helper.diff");
        assert_eq!(plan["fallback_triggered"], false, "{framework}: {plan:#}");
        assert!(selected(&plan).is_empty(), "{framework}: {plan:#}");
        assert!(
            has_deleted_warning(&plan, deleted),
            "{framework}: expected deleted-file warning for {deleted}: {plan:#}"
        );

        let root = fixture("lang-deleted-test-helpers").join(subdir);
        let paths = run(&[
            "tests",
            "plan",
            framework,
            "--root",
            root.to_str().unwrap(),
            "--diff",
            root.join("delete-untested-helper.diff").to_str().unwrap(),
            "--format",
            "paths",
        ]);
        assert!(paths.status.success());
        let stderr = String::from_utf8_lossy(&paths.stderr);
        assert!(
            stderr.contains(deleted) && stderr.contains("could not be determined"),
            "{framework}: expected stderr warning for {deleted}, got: {stderr:?}"
        );
    }
}

#[test]
fn deleted_python_helper_selects_its_package_and_all_keeps_deletion_warnings() {
    assert_helper_fallback(
        "python",
        "python-nested",
        "delete-helper.diff",
        "app/tests/support/factory.py",
        "app/tests/test_app.py",
    );
    assert_deleted_test_clean("python", "python-nested", "delete-test.diff");
    let root = fixture("lang-deleted-test-helpers").join("python-nested");
    let plan = plan_diff_in(
        "python",
        &root,
        "delete-source.diff",
        &["--environment", "all"],
    );
    assert!(has_deleted_warning(&plan, "app/plum.py"), "{plan:#}");
    assert_eq!(
        selected(&plan),
        ["app/tests/test_app.py", "orchard/tests/test_orchard.py"]
    );
    assert_eq!(plan["groups"][0]["type"], "all");
}

#[test]
fn cargo_deleted_entry_retains_package_selection_without_unknown_users_warning() {
    for diff in ["delete-test.diff", "delete-main.diff"] {
        let plan = plan_diff("cargo", "cargo-nested", diff);
        assert_eq!(selected(&plan), ["bakery/tests/loaf_test.rs"]);
        assert_eq!(plan["warnings"], serde_json::json!([]));
    }
}

#[test]
fn cargo_disabled_discovery_distinguishes_helpers_from_declared_entries() {
    let helper = plan_diff("cargo", "cargo-nested", "delete-disabled-helper.diff");
    assert!(
        has_deleted_warning(&helper, "pantry/tests/loaf_factory.rs"),
        "{helper:#}"
    );
    let entry = plan_diff("cargo", "cargo-nested", "delete-explicit.diff");
    assert_eq!(entry["warnings"], serde_json::json!([]));
    for plan in [&helper, &entry] {
        assert_eq!(selected(plan), ["pantry/tests/flour_test.rs"]);
    }
}

#[test]
fn cargo_deleted_helpers_warn_and_clean_doc_does_not() {
    let root = fixture("lang-deleted-test-helpers").join("cargo-nested");
    let helper = "bakery/tests/common/loaf_factory.rs";
    let helper_plan = plan_diff("cargo", "cargo-nested", "delete-helper.diff");
    assert_eq!(helper_plan["fallback_triggered"], true, "{helper_plan:#}");
    assert_eq!(
        selected(&helper_plan),
        vec!["bakery/tests/loaf_test.rs"],
        "{helper_plan:#}"
    );
    assert!(
        has_deleted_warning(&helper_plan, helper),
        "cargo: expected untraced-deleted-file warning for {helper}: {helper_plan:#}"
    );
    let helper_paths = run(&[
        "tests",
        "plan",
        "cargo",
        "--root",
        root.to_str().unwrap(),
        "--diff",
        root.join("delete-helper.diff").to_str().unwrap(),
        "--format",
        "paths",
    ]);
    assert!(helper_paths.status.success());
    let helper_stderr = String::from_utf8_lossy(&helper_paths.stderr);
    assert!(
        helper_stderr.contains(helper) && helper_stderr.contains("could not be determined"),
        "cargo: expected stderr warning for {helper}, got: {helper_stderr:?}"
    );

    let untested = "empty/tests/common/empty_factory.rs";
    let untested_plan = plan_diff("cargo", "cargo-nested", "delete-untested-helper.diff");
    assert!(
        selected(&untested_plan).is_empty(),
        "cargo: expected no tests for untested crate: {untested_plan:#}"
    );
    assert!(
        has_deleted_warning(&untested_plan, untested),
        "cargo: expected untraced-deleted-file warning for {untested}: {untested_plan:#}"
    );
    let untested_paths = run(&[
        "tests",
        "plan",
        "cargo",
        "--root",
        root.to_str().unwrap(),
        "--diff",
        root.join("delete-untested-helper.diff").to_str().unwrap(),
        "--format",
        "paths",
    ]);
    assert!(untested_paths.status.success());
    let untested_stderr = String::from_utf8_lossy(&untested_paths.stderr);
    assert!(
        untested_stderr.contains(untested) && untested_stderr.contains("could not be determined"),
        "cargo: expected stderr warning for {untested}, got: {untested_stderr:?}"
    );

    assert_deleted_test_clean("cargo", "cargo-nested", "delete-doc.diff");
}

#[test]
fn generic_deleted_file_warning_stays_off_stderr() {
    let root = fixture("lang-deleted-test-helpers").join("php-nested");
    let diff = root.join("delete-helper.diff");
    let json_output = run(&[
        "tests",
        "plan",
        "--root",
        root.to_str().unwrap(),
        "--diff",
        diff.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(
        json_output.status.success(),
        "{}",
        String::from_utf8_lossy(&json_output.stderr)
    );
    let plan: Value = serde_json::from_str(&stdout(&json_output)).unwrap();
    assert!(
        plan["warnings"].as_array().unwrap().iter().any(|warning| {
            warning["type"] == "deleted-file"
                && warning["file"] == "bakery/tests/Support/LoafFactory.php"
        }),
        "expected generic deleted-file warning in JSON: {plan:#}"
    );
    for format in ["paths", "commands"] {
        let output = run(&[
            "tests",
            "plan",
            "--root",
            root.to_str().unwrap(),
            "--diff",
            diff.to_str().unwrap(),
            "--format",
            format,
        ]);
        assert!(output.status.success());
        assert!(
            output.stderr.is_empty(),
            "format {format} should not print generic deleted-file warning to stderr: {:?}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn edited_php_test_helper_triggers_owning_package_fallback() {
    let plan = plan_diff("php", "php-edited-helper", "edit-helper.diff");
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    let tests = selected(&plan);
    assert!(
        tests.contains(&"bakery/tests/Unit/LoafTest.php"),
        "expected owning package test in selection: {plan:#}"
    );
    assert!(
        !tests.contains(&"pantry/tests/Unit/FlourTest.php"),
        "expected sibling package test to stay unselected: {plan:#}"
    );
    assert!(
        plan["warnings"].as_array().unwrap().is_empty(),
        "edited helper should not emit warnings: {plan:#}"
    );
}
