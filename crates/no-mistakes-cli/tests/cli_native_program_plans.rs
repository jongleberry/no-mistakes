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
    ("python", "greet/greeting.py", "e2e/test_run.py", false),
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
