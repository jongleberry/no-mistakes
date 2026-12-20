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
        ("swift", "suite/Tests/OrbitChecks/Unnamed.swift"),
        ("swift", "suite/Tests/OrbitChecks/Shared.swift"),
        ("dotnet", "managed/Pair.cs"),
        ("dotnet", "managed/Shared.cs"),
        ("dotnet", "managed/Broken.cs"),
        ("dotnet", "managed/Inherited.cs"),
        ("dotnet", "managed/Parent.cs"),
        ("swift", "suite/Tests/OrbitChecks/Parent.swift"),
        ("swift", "suite/Tests/OrbitChecks/Combined.swift"),
        ("dotnet", "managed/AssemblyHooks.cs"),
        ("dotnet", "managed/Partial.cs"),
        ("dotnet", "managed/Setup.cs"),
        ("dotnet", "managed/AliasedSetup.cs"),
        ("dotnet", "managed/ConditionalSetup.cs"),
        ("dotnet", "managed/ConditionalLocalAlias.cs"),
        ("dotnet", "managed/ConditionalHelper.cs"),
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
        "--changed-file",
        "managed/North.cs",
        "--json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let tests = plan["selected_tests"].as_array().unwrap();
    assert_eq!(tests.len(), 3);
    for test in tests.iter().filter(|test| {
        matches!(
            test["test_file"].as_str(),
            Some("managed/East.cs" | "managed/West.cs")
        )
    }) {
        assert_eq!(test["full_suite"], true);
        assert_eq!(
            test["full_suite_reason"],
            "VSTest filter exceeds the command budget"
        );
    }
    let north = tests
        .iter()
        .find(|test| test["test_file"] == "managed/North.cs")
        .unwrap();
    assert_eq!(north["full_suite"], false);
    assert_eq!(north["targets"].as_array().unwrap().len(), 1);
    assert!(north["targets"][0]["runner_args"]
        .as_array()
        .unwrap()
        .iter()
        .any(|arg| arg.as_str().unwrap() == "FullyQualifiedName~NorthRegionalIntegrationScenario"));
    assert_eq!(
        plan["execution_targets"][0]["runner_args"],
        json!(["managed/Checks.csproj", "--no-restore"])
    );
    let east = tests
        .iter()
        .find(|test| test["test_file"] == "managed/East.cs")
        .unwrap();
    assert_eq!(east["targets"].as_array().unwrap().len(), 2);
    let linked = east["targets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|target| target["config"] == "managed/LinkedChecks.csproj")
        .unwrap();
    let linked_args = linked["runner_args"].as_array().unwrap();
    assert!(linked_args.iter().any(|arg| arg == "--filter"), "{linked}");
    assert!(linked_args.iter().any(|arg| arg
        .as_str()
        .unwrap()
        .contains("EastRegionalIntegrationScenario0")));
    let west = tests
        .iter()
        .find(|test| test["test_file"] == "managed/West.cs")
        .unwrap();
    assert_eq!(west["targets"].as_array().unwrap().len(), 1);
}

#[test]
fn inherited_cases_keep_impacted_checks_broad() {
    let root = saved_fixture::materialize("test-plan", "native-class-filters");
    let swift = json!([
        "swift",
        "test",
        "--package-path",
        "suite",
        "--filter",
        "OrbitChecks"
    ]);
    for (file, command) in [
        ("suite/Tests/OrbitChecks/Combined.swift", swift.clone()),
        ("suite/Tests/OrbitChecks/Parent.swift", swift),
        (
            "managed/Parent.cs",
            json!(["dotnet", "test", "managed/Checks.csproj", "--no-restore"]),
        ),
    ] {
        let output = run(&[
            "impacted-checks",
            "--root",
            root.path().to_str().unwrap(),
            file,
            "--format",
            "json",
        ]);
        assert!(output.status.success(), "{output:?}");
        let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
        assert_eq!(report["checks"][0]["command"], command, "{file}");
    }
}
