use crate::common::{fixture, run, stdout};

/// One program for each native planner. A unit test uses the changed source, and
/// an end-to-end test starts the program without importing it. A unit test says
/// nothing about that end-to-end test, so it must not take it out of the plan.
///
/// `false` records a planner that still loses it.
const PLANNERS: [(&str, &str, &str, bool); 11] = [
    ("go", "cmd/greet/greeting.go", "e2e/run_test.go", true),
    ("cargo", "src/greeting.rs", "tests/run.rs", true),
    (
        "swift",
        "Sources/Greeting/Greeting.swift",
        "Tests/RunTests/RunTests.swift",
        true,
    ),
    (
        "dotnet",
        "src/Greet/Greeting.cs",
        "tests/Greet.E2E/RunTests.cs",
        false,
    ),
    ("python", "greet/greeting.py", "e2e/test_run.py", true),
    (
        "rails",
        "app/services/greeting.rb",
        "spec/e2e/run_spec.rb",
        false,
    ),
    ("php", "app/Greeting.php", "tests/e2e/RunTest.php", false),
    (
        "java",
        "src/main/java/com/example/greet/Greeting.java",
        "src/test/java/com/example/e2e/RunTest.java",
        false,
    ),
    (
        "kotlin",
        "src/main/kotlin/com/example/greet/Greeting.kt",
        "src/test/kotlin/com/example/e2e/RunTest.kt",
        false,
    ),
    (
        "elixir",
        "lib/greet/greeting.ex",
        "test/e2e/run_test.exs",
        false,
    ),
    ("dart", "lib/greeting.dart", "test/e2e/run_test.dart", false),
];

#[test]
fn a_unit_test_does_not_take_the_end_to_end_test_out_of_a_native_plan() {
    for (framework, changed, end_to_end, kept) in PLANNERS {
        let root = fixture("native-program-tests").join(framework);
        assert!(root.join(end_to_end).is_file(), "{framework}");
        let output = run(&[
            "tests",
            "plan",
            "--full-suite-threshold=off",
            framework,
            "--root",
            root.to_str().unwrap(),
            "--changed-file",
            changed,
            "--format",
            "paths",
        ]);
        assert!(output.status.success(), "{framework}: {output:?}");
        let selected = stdout(&output);
        let unit_tests = selected.lines().filter(|path| *path != end_to_end).count();
        assert_eq!(unit_tests, 1, "{framework}: {selected}");
        assert_eq!(
            selected.lines().any(|path| path == end_to_end),
            kept,
            "{framework}: {selected}"
        );
    }
}

fn python_plan(root: &std::path::Path, changed: &str) -> serde_json::Value {
    let output = run(&[
        "tests",
        "plan",
        "python",
        "--full-suite-threshold=off",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        changed,
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn selected(report: &serde_json::Value) -> Vec<&str> {
    report["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect()
}

#[test]
fn python_module_launch_follows_the_entry_point_and_its_imports() {
    for changed in ["shop/price.py", "shop/amount.py", "shop/__init__.py"] {
        let report = python_plan(&fixture("python-module-launch"), changed);
        assert_eq!(
            selected(&report),
            ["tests/test_price.py", "tests/test_unit.py"],
            "{report}"
        );
        assert_eq!(report["warnings"], serde_json::json!([]));
    }
    let report = python_plan(
        &fixture("native-program-tests").join("python"),
        "greet/__main__.py",
    );
    assert_eq!(selected(&report), ["e2e/test_run.py"]);
}

#[test]
fn python_launchers_respect_bindings_and_warn_for_computed_modules() {
    let report = python_plan(&fixture("python-launch-forms"), "price.py");
    assert_eq!(
        selected(&report),
        [
            "test_bytecode.py",
            "test_combined.py",
            "test_hash.py",
            "test_isolated.py",
            "test_isolated_module.py",
            "test_literal.py",
            "test_popen.py",
            "test_run.py",
            "test_script.py",
            "test_separator.py",
            "test_unbuffered.py",
            "test_warning.py",
            "test_xoption.py",
        ],
        "{report}"
    );
    let warnings = report["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 2, "{report}");
    assert_eq!(warnings[0]["type"], "python-import-unresolved");
    assert_eq!(warnings[0]["file"], "test_dynamic.py");
    assert!(warnings[0]["message"].as_str().unwrap().contains("-m"));
}

#[test]
fn python_launchers_follow_literal_cwd_and_warn_only_for_local_misses() {
    let root = fixture("python-launch-forms");
    let report = python_plan(&root, "service/shop/price.py");
    assert_eq!(
        selected(&report),
        ["test_cwd.py", "test_cwd_script.py", "test_unit.py"],
        "{report}"
    );
    let warnings = report["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 2, "{report}");
    assert_eq!(warnings[1]["type"], "python-import-unresolved");
    assert_eq!(warnings[1]["file"], "test_missing_root.py");
    assert!(warnings[1]["message"]
        .as_str()
        .unwrap()
        .contains("shop.price"));
    let report = python_plan(&root, "service/shop/__init__.py");
    assert_eq!(
        selected(&report),
        ["test_cwd.py", "test_unit.py"],
        "{report}"
    );
}

#[test]
fn python_narrow_launch_resolves_repository_cwd() {
    let report = python_plan(&fixture("python-narrow-launch"), "service/shop/price.py");
    assert_eq!(
        selected(&report),
        ["service/test_cwd_script.py", "service/test_unit.py"],
        "{report}"
    );
}

#[test]
fn python_narrow_launch_warns_for_local_misses() {
    let report = python_plan(&fixture("python-narrow-launch"), "service/shop/price.py");
    let warnings = report["warnings"].as_array().unwrap();
    for (file, target, advice) in [
        (
            "service/test_module.py",
            "jobs.total",
            "Add `tools` to `tests.python.packages`",
        ),
        (
            "service/test_script.py",
            "jobs/total.py",
            "Add `tools` to `tests.python.packages`",
        ),
        ("service/test_suffix.py", "shop/price.py", "cwd"),
    ] {
        assert!(
            warnings.iter().any(|warning| {
                let message = warning["message"].as_str().unwrap();
                warning["type"] == "python-import-unresolved"
                    && warning["file"] == file
                    && message.contains(target)
                    && message.contains(advice)
            }),
            "{report}"
        );
    }
    assert_eq!(warnings.len(), 3);
}
