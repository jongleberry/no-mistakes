// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{fixture, run, stdout};
use serde_json::Value;

fn plan_diff(framework: &str, subdir: &str, diff: &str) -> Value {
    let root = fixture("lang-deleted-test-helpers").join(subdir);
    let output = run(&[
        "tests",
        "plan",
        framework,
        "--root",
        root.to_str().unwrap(),
        "--diff",
        root.join(diff).to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(
        output.status.success(),
        "{framework}/{subdir}/{diff}: {}",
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
        warning["type"] == "deleted-file" && warning["file"] == expected_file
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
        (
            "php",
            "php-nested",
            "empty/tests/Support/EmptyFactory.php",
        ),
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
