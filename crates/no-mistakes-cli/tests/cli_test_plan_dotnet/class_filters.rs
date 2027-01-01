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
fn final_xctest_subclasses_use_the_local_base() {
    let root = saved_fixture::materialize("test-plan", "native-class-filters");
    for (name, expected) in [
        ("Pen", r"^OrbitChecks\.(PenChecks)/"),
        ("Brush", r"^OrbitChecks\.(BrushChecks)/"),
        ("Nib", r"^OrbitChecks\.(NibChecks)/"),
        ("Open", "OrbitChecks"),
        ("Uncertain", "OrbitChecks"),
        ("Other", "OrbitChecks"),
        ("SharedMember", "OrbitChecks"),
        ("InkBase", "OrbitChecks"),
    ] {
        let file = format!("suite/Tests/OrbitChecks/{name}.swift");
        let output = run(&[
            "tests",
            "plan",
            "swift",
            "--root",
            root.path().to_str().unwrap(),
            "--changed-file",
            &file,
            "--json",
        ]);
        assert!(output.status.success(), "{output:?}");
        let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
        let selected = plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .find(|test| test["test_file"] == file)
            .unwrap();
        let args = json!(["--package-path", "suite", "--filter", expected]);
        assert_eq!(selected["targets"][0]["runner_args"], args, "{name}");
        assert_eq!(plan["execution_targets"][0]["runner_args"], args, "{name}");
        assert_eq!(selected["full_suite"], expected == "OrbitChecks");
    }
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
    let mut east_classes: Vec<String> = (0..165)
        .map(|index| format!("EastRegionalIntegrationScenario{index}"))
        .collect();
    east_classes.sort();
    let east_filter = east_classes
        .iter()
        .map(|name| format!("FullyQualifiedName~{name}"))
        .collect::<Vec<_>>()
        .join("|");
    let mut linked_classes = east_classes;
    linked_classes.push("NorthRegionalIntegrationScenario".into());
    linked_classes.sort();
    let linked_group_filter = linked_classes
        .iter()
        .map(|name| format!("FullyQualifiedName~{name}"))
        .collect::<Vec<_>>()
        .join("|");

    let tests = plan["selected_tests"].as_array().unwrap();
    assert_eq!(tests.len(), 3);
    let north = tests
        .iter()
        .find(|test| test["test_file"] == "managed/North.cs")
        .unwrap();
    assert_eq!(north["full_suite"], false);
    assert_eq!(north["full_suite_reason"], Value::Null);
    assert_eq!(north["targets"].as_array().unwrap().len(), 1);
    assert_eq!(north["targets"][0]["config"], "managed/LinkedChecks.csproj");
    assert_eq!(north["targets"][0]["project"], "LinkedChecks");
    assert_eq!(
        north["targets"][0]["runner_args"],
        json!([
            "managed/LinkedChecks.csproj",
            "--no-restore",
            "--filter",
            "FullyQualifiedName~NorthRegionalIntegrationScenario"
        ])
    );

    let east = tests
        .iter()
        .find(|test| test["test_file"] == "managed/East.cs")
        .unwrap();
    assert_eq!(east["full_suite"], true);
    assert_eq!(
        east["full_suite_reason"],
        "VSTest filter exceeds the command budget"
    );
    let east_targets = east["targets"].as_array().unwrap();
    assert_eq!(east_targets.len(), 2);
    let east_managed = east_targets
        .iter()
        .find(|target| target["config"] == "managed/Checks.csproj")
        .unwrap();
    assert_eq!(east_managed["project"], "Checks");
    assert_eq!(
        east_managed["runner_args"],
        json!(["managed/Checks.csproj", "--no-restore"])
    );
    let east_linked = east_targets
        .iter()
        .find(|target| target["config"] == "managed/LinkedChecks.csproj")
        .unwrap();
    assert_eq!(east_linked["project"], "LinkedChecks");
    assert_eq!(
        east_linked["runner_args"],
        json!([
            "managed/LinkedChecks.csproj",
            "--no-restore",
            "--filter",
            east_filter
        ])
    );

    let west = tests
        .iter()
        .find(|test| test["test_file"] == "managed/West.cs")
        .unwrap();
    assert_eq!(west["full_suite"], true);
    assert_eq!(
        west["full_suite_reason"],
        "VSTest filter exceeds the command budget"
    );
    assert_eq!(west["targets"].as_array().unwrap().len(), 1);
    assert_eq!(west["targets"][0]["config"], "managed/Checks.csproj");
    assert_eq!(west["targets"][0]["project"], "Checks");
    assert_eq!(
        west["targets"][0]["runner_args"],
        json!(["managed/Checks.csproj", "--no-restore"])
    );

    let execution_targets = plan["execution_targets"].as_array().unwrap();
    assert_eq!(execution_targets.len(), 2);
    let checks_group = execution_targets
        .iter()
        .find(|target| target["config"] == "managed/Checks.csproj")
        .unwrap();
    assert_eq!(checks_group["project"], "Checks");
    assert_eq!(
        checks_group["test_files"],
        json!(["managed/East.cs", "managed/West.cs"])
    );
    assert_eq!(
        checks_group["runner_args"],
        json!(["managed/Checks.csproj", "--no-restore"])
    );
    let linked_group = execution_targets
        .iter()
        .find(|target| target["config"] == "managed/LinkedChecks.csproj")
        .unwrap();
    assert_eq!(linked_group["project"], "LinkedChecks");
    assert_eq!(
        linked_group["test_files"],
        json!(["managed/East.cs", "managed/North.cs"])
    );
    assert_eq!(
        linked_group["runner_args"],
        json!([
            "managed/LinkedChecks.csproj",
            "--no-restore",
            "--filter",
            linked_group_filter
        ])
    );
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

#[test]
fn sealed_class_filters_require_a_covered_owner() {
    let root = saved_fixture::materialize("test-plan", "native-class-filters");
    for (file, filter) in [
        ("managed/Sealed.cs", Some("FullyQualifiedName~ParcelChecks")),
        ("managed/Uncovered.cs", None),
    ] {
        let output = run(&[
            "tests",
            "plan",
            "dotnet",
            "--root",
            root.path().to_str().unwrap(),
            "--changed-file",
            file,
            "--json",
        ]);
        assert!(output.status.success(), "{output:?}");
        let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
        let mut expected = vec!["managed/Checks.csproj", "--no-restore"];
        if let Some(name) = filter {
            expected.extend(["--filter", name]);
        }
        assert_eq!(plan["execution_targets"][0]["runner_args"], json!(expected));
        assert_eq!(plan["selected_tests"][0]["full_suite"], filter.is_none());
    }
}
