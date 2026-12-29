use crate::common::{fixture, run, stdout};
use serde_json::Value;

fn query(args: &[&str]) -> Value {
    let root = fixture("native-runtime-reads");
    let mut command = args.to_vec();
    command.extend(["--root", root.to_str().unwrap(), "--format", "json"]);
    let output = run(&command);
    assert!(output.status.success(), "{output:?}");
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn plan(framework: &str, input: &str, tests: &[&str]) -> Value {
    let result = query(&[
        "tests",
        "plan",
        "--full-suite-threshold=off",
        framework,
        "--changed-file",
        input,
    ]);
    let files: Vec<_> = result["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect();
    assert_eq!(files, tests, "{input}: {result}");
    assert_eq!(result["fallback_triggered"], false);
    result
}

#[test]
fn package_inputs_select_tests_without_inventing_readers() {
    for file in ["a/testdata/x.txt", "a/testdata/sub/other.txt"] {
        let report = plan("go", file, &["a/a_test.go", "a/other_test.go"]);
        assert!(
            report.get("unaccounted_changed_files").is_none(),
            "{report}"
        );
    }
    let direct = query(&[
        "dependents",
        "a/testdata/x.txt",
        "--relationship",
        "resource",
    ]);
    assert_eq!(direct["files"][0]["path"], "a/a_test.go", "{direct}");
    assert_eq!(direct["files"].as_array().unwrap().len(), 1);
    let unknown = query(&["dependents", "a/testdata/sub/other.txt"]);
    assert_eq!(unknown["files"], serde_json::json!([]));
}

#[test]
fn reads_trace_to_tests_through_imports_and_literal_directories() {
    for (framework, file, test) in [
        ("go", "a/input.txt", "a/other_test.go"),
        ("go", "a/entries/item.txt", "a/other_test.go"),
        ("python", "shop/sql/report.sql", "tests/test_report.py"),
        ("go", "a/second.txt", "a/other_test.go"),
        ("python", "tests/branch.txt", "tests/test_data.py"),
        ("python", "tests/raw.txt", "tests/test_open.py"),
    ] {
        let report = plan(framework, file, &[test]);
        assert!(
            report["selected_tests"][0]["reasons"]
                .as_array()
                .unwrap()
                .iter()
                .any(|reason| reason["via"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|kind| kind == "resource")),
            "{report}"
        );
    }
}

#[test]
fn computed_inputs_are_unaccounted() {
    for (framework, file) in [
        ("go", "a/unknown.txt"),
        ("python", "tests/unused.txt"),
        ("java", "src/test/resources/value.txt"),
        ("php", "tests/value.txt"),
    ] {
        let report = plan(framework, file, &[]);
        assert_eq!(
            report["warnings"][0]["type"], "unaccounted-change",
            "{report}"
        );
        assert_eq!(report["warnings"][0]["file"], file);
    }
}

#[test]
fn all_frameworks_keep_only_go_tests_for_package_data() {
    let report = query(&[
        "tests",
        "plan",
        "--changed-file",
        "a/testdata/sub/other.txt",
    ]);
    let selected = report["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(selected, ["a/a_test.go", "a/other_test.go"], "{report}");
}

#[test]
fn relative_imports_can_replace_builtin_open() {
    let report = query(&[
        "dependents",
        "tests/unused.txt",
        "--relationship",
        "resource",
    ]);
    assert_eq!(report["files"], serde_json::json!([]));
}

#[test]
fn readers_respect_deferred_imports_and_local_bindings() {
    plan("go", "a/restored.txt", &["a/other_test.go"]);
    plan("go", "a/initializer.txt", &["a/other_test.go"]);
    plan("python", "tests/late.txt", &["tests/test_late.py"]);
    let root = fixture("native-runtime-reads");
    if root.join("tests/link.txt").is_symlink() {
        plan(
            "python",
            "tests/link.txt",
            &[
                "tests/test_link.py",
                "tests/test_resolved.py",
                "tests/test_sibling.py",
            ],
        );
        let union = query(&[
            "tests",
            "plan",
            "--full-suite-threshold=off",
            "--changed-file",
            "shared/linked.txt",
        ]);
        let selected: Vec<_> = union["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|test| test["test_file"].as_str().unwrap())
            .collect();
        assert_eq!(selected, ["tests/test_link.py", "tests/test_resolved.py"]);
        plan("python", "shared/sibling.txt", &["tests/test_sibling.py"]);
        plan(
            "python",
            "shared/linked.txt",
            &["tests/test_link.py", "tests/test_resolved.py"],
        );
    }
}

#[test]
fn defaults_and_module_exception_cleanup_keep_readers() {
    plan(
        "python",
        "tests/data.json",
        &["tests/test_data.py", "tests/test_defaults.py"],
    );
    plan(
        "python",
        "tests/other.txt",
        &["tests/test_defaults.py", "tests/test_open.py"],
    );
}

#[test]
fn rails_warns_when_no_test_accounts_for_bundler_inputs() {
    let root = fixture("rails-dependency-inputs");
    let output = run(&[
        "impacted-checks",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
        "Gemfile.lock",
        "parcel.gemspec",
        "README.md",
    ]);
    assert!(output.status.success(), "{output:?}");
    let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let warnings: Vec<_> = report["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|warning| {
            assert_eq!(warning["type"], "unaccounted-change");
            warning["file"].as_str().unwrap()
        })
        .collect();
    assert_eq!(warnings, ["Gemfile.lock", "parcel.gemspec"]);
}

fn junit_plan(changed: &str, format: &str) -> std::process::Output {
    let root = fixture("junit-discovery");
    let output = run(&[
        "tests",
        "plan",
        "java",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        changed,
        "--format",
        format,
        "--lock-timeout",
        "0",
    ]);
    assert!(output.status.success(), "{output:?}");
    output
}

#[test]
fn junit_discovery_prints_warning_on_stderr_for_paths_and_commands() {
    let changed = "plain/src/main/java/plain/Hook.java";
    let expected = format!(
        "warning: {changed}: Tests using a JUnit extension registered in `plain/src/test/resources/META-INF/services/org.junit.jupiter.api.extension.Extension` may be missing. Run the suites that load this descriptor with extension autodetection enabled."
    );
    for format in ["paths", "commands"] {
        let output = junit_plan(changed, format);
        let stderr = String::from_utf8(output.stderr.clone()).unwrap();
        assert!(
            stderr.lines().any(|line| line == expected),
            "{format}: {stderr}"
        );
        assert!(stdout(&output).contains("DirectTest"));
        assert!(!stdout(&output).contains("warning:"));
    }
}

fn assert_junit_warning(changed: &str, module: &str) {
    let report: Value = serde_json::from_slice(&junit_plan(changed, "json").stdout).unwrap();
    let descriptor = format!(
        "{module}/src/test/resources/META-INF/services/org.junit.jupiter.api.extension.Extension"
    );
    assert!(
        report["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|warning| {
                warning["type"] == "junit-extension-autodetection"
                    && warning["file"] == changed
                    && warning["message"].as_str().unwrap().contains(&descriptor)
            }),
        "{report}"
    );
}

#[test]
fn junit_discovery_sibling_build_cannot_disable_enabled_module() {
    assert_junit_warning(
        "modules/first/src/main/java/first/Hook.java",
        "modules/first",
    );
}

#[test]
fn junit_discovery_later_task_cannot_disable_enabled_task() {
    assert_junit_warning("tasks/src/main/java/tasks/Hook.java", "tasks");
}

#[test]
fn junit_discovery_nested_provider_uses_outer_source_file() {
    assert_junit_warning("nested/src/main/java/nested/Outer.java", "nested");
}

#[test]
fn symfony_warns_only_for_unaccounted_test_data() {
    assert_php_data_warnings(
        "php-symfony-test-data",
        &[
            "tests/value.yaml",
            "tests/services.yml",
            "config/services.yaml",
            "docs/example.yml",
            "data/extra.yml",
        ],
        &["data/extra.yml", "tests/value.yaml"],
    );
}

#[test]
fn warns_for_data_beside_discovered_php_tests() {
    assert_php_data_warnings(
        "php-discovered-test-data",
        &[
            "Tests/value.yaml",
            "src/Foo/data.json",
            "src/Other/data.json",
        ],
        &["Tests/value.yaml", "src/Foo/data.json"],
    );
}

fn assert_php_data_warnings(project: &str, changes: &[&str], expected: &[&str]) {
    let root = fixture(project);
    let mut args = vec![
        "test",
        "plan",
        "--full-suite-threshold=off",
        "php",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ];
    for file in changes {
        args.extend(["--changed-file", *file]);
    }
    let output = run(&args);
    assert!(output.status.success(), "{output:?}");
    let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(report["selected_tests"], serde_json::json!([]));
    assert_eq!(report["fallback_triggered"], false);
    let warnings = report["warnings"].as_array().unwrap();
    let files: Vec<_> = warnings
        .iter()
        .map(|warning| {
            assert_eq!(warning["type"], "unaccounted-change");
            warning["file"].as_str().unwrap()
        })
        .collect();
    assert_eq!(files, expected, "{report}");
}
