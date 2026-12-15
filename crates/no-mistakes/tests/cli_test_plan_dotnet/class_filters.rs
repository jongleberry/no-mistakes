use super::{run, saved_fixture, stdout};
use serde_json::{json, Value};

#[test]
fn native_class_filters() {
    let root = saved_fixture::materialize("test-plan", "native-class-filters");
    let mut rows = Vec::new();
    for (framework, file) in [
        ("swift", "suite/Tests/OrbitChecks/Pair.swift"),
        ("swift", "suite/Tests/OrbitChecks/More.swift"),
        ("swift", "suite/Tests/OrbitChecks/Mixed.swift"),
        ("swift", "suite/Tests/OrbitChecks/Shared.swift"),
        ("dotnet", "managed/Pair.cs"),
        ("dotnet", "managed/Shared.cs"),
        ("dotnet", "managed/Broken.cs"),
        ("dotnet", "managed/Inherited.cs"),
        ("dotnet", "managed/Setup.cs"),
        ("swift", "suite/Tests/OrbitChecks/Alias.swift"),
    ] {
        let output = run(&[
            "tests",
            "plan",
            framework,
            "--root",
            root.path().to_str().unwrap(),
            "--changed-file",
            file,
            "--json",
        ]);
        assert!(output.status.success(), "{:?}", output);
        let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
        let selected = plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["test_file"] == file)
            .unwrap();
        assert_eq!(selected["test_file"], file);
        let args = &selected["targets"][0]["runner_args"];
        assert_eq!(args, &plan["execution_targets"][0]["runner_args"]);
        rows.push(json!([
            file,
            selected["full_suite"],
            selected["full_suite_reason"],
            args
        ]));
    }
    insta::assert_snapshot!(
        "native_class_filters",
        serde_json::to_string_pretty(&rows).unwrap()
    );
}

#[test]
fn oversized_group_retains_project_command() {
    let root = saved_fixture::materialize("test-plan", "native-class-filters");
    let output = run(&[
        "tests",
        "plan",
        "dotnet",
        "--root",
        root.path().to_str().unwrap(),
        "--changed-file",
        "managed/East.cs",
        "--changed-file",
        "managed/West.cs",
        "--json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let tests = plan["selected_tests"].as_array().unwrap();
    assert_eq!(tests.len(), 2);
    for test in tests {
        assert_eq!(test["full_suite"], true);
        assert_eq!(
            test["full_suite_reason"],
            "VSTest filter exceeds the command budget"
        );
    }
    assert_eq!(
        plan["execution_targets"][0]["runner_args"],
        json!(["managed/Checks.csproj", "--no-restore"])
    );
}
