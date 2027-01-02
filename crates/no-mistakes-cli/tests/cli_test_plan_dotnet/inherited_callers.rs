use super::{run, saved_fixture, stdout};
use serde_json::Value;
use std::path::Path;

fn query(root: &Path, args: &[&str]) -> Value {
    let output = run(&[
        args,
        &["--root", root.to_str().unwrap(), "--format", "json"],
    ]
    .concat());
    assert!(output.status.success(), "{args:?}: {output:?}");
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn callers(rows: &Value) -> Vec<(&str, bool)> {
    rows.as_array()
        .unwrap()
        .iter()
        .map(|row| (row["file"].as_str().unwrap(), row["possible"] == true))
        .collect()
}

#[test]
fn inherited_class_calls_agree_across_queries_and_test_plan() {
    let fixture = saved_fixture::materialize("symbols", "csharp-inheritance");
    let root = fixture.path();
    let file = "Shop/Jar.cs";
    let impact = query(
        root,
        &[
            "symbols",
            file,
            "--mode",
            "signature-impact",
            "--symbol",
            "Seal",
        ],
    );
    let expected = [
        ("Shop/Array.cs", false),
        ("Shop/Field.cs", false),
        ("Shop/Local.cs", false),
        ("Shop/Loop.cs", false),
        ("Shop/OverloadCall.cs", true),
        ("Shop/OverloadTwoLevels.cs", true),
        ("Shop/OverrideCall.cs", false),
        ("Shop/Parameter.cs", false),
        ("Shop/ProtectedCall.cs", true),
        ("Shop/TwoLevels.cs", false),
        ("Shop/UnknownBase.cs", true),
    ];
    assert_eq!(callers(&impact["productionCallers"]), expected, "{impact}");
    assert_eq!(
        callers(&impact["testCallers"]),
        [("Checks/JarTests.cs", false)]
    );
    assert_eq!(impact["suggestedTests"][0]["file"], "Checks/JarTests.cs");
    assert_eq!(impact["warnings"][0]["type"], "inferred-receiver");
    assert!(impact["warnings"][0]["message"]
        .as_str()
        .unwrap()
        .contains("base"));
    let sites = query(root, &["call-sites", file, "Seal"]);
    let mut all = vec![("Checks/JarTests.cs", false)];
    all.extend(expected);
    assert_eq!(callers(&sites["callSites"]), all, "{sites}");
    let inspect = query(root, &["call-sites", file, "Inspect"]);
    assert_eq!(
        callers(&inspect["callSites"]),
        [("Shop/Factory.cs", true), ("Shop/TwoLevels.cs", false)],
        "{inspect}"
    );

    let dead = query(root, &["dead-exports", file, "Inspect", "Latch", "Pack", "Seal"]);
    let rows = &dead["results"];
    assert_eq!(rows[0]["referenced"], true, "{dead}");
    assert_eq!(rows[1]["uncertain"], true, "{dead}");
    assert_eq!(rows[2]["uncertain"], true, "{dead}");
    assert_eq!(rows[3]["importerCount"], 8, "{dead}");

    let plan = query(
        root,
        &[
            "tests",
            "plan",
            "dotnet",
            "--changed-file",
            file,
            "--full-suite-threshold",
            "off",
        ],
    );
    assert!(
        plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["test_file"] == "Checks/JarTests.cs"),
        "{plan}"
    );
}

#[test]
fn inferred_instance_does_not_add_an_unrelated_extension_caller() {
    let fixture = saved_fixture::materialize("symbols", "csharp-extension-callers");
    let impact = query(
        fixture.path(),
        &[
            "symbols",
            "Lib/Scale.cs",
            "--mode",
            "signature-impact",
            "--symbol",
            "Twice",
        ],
    );
    assert_eq!(
        callers(&impact["testCallers"]),
        [("Tests/Checks.cs", true)],
        "{impact}"
    );
}

#[test]
fn default_method_through_derived_interface_and_cast() {
    let fixture = saved_fixture::materialize("symbols", "csharp-inheritance");
    let root = fixture.path();
    let file = "Shop/IDefault.cs";
    let impact = query(
        root,
        &[
            "symbols",
            file,
            "--mode",
            "signature-impact",
            "--symbol",
            "Label",
        ],
    );
    let sites = query(root, &["call-sites", file, "Label"]);
    for rows in [&impact["productionCallers"], &sites["callSites"]] {
        assert_eq!(
            callers(rows),
            [
                ("Shop/DefaultCall.cs", false),
                ("Shop/Interfaces.cs", false),
                ("Shop/UnknownInterface.cs", true),
            ],
            "{rows}"
        );
    }
    assert_eq!(impact["warnings"][0]["type"], "inferred-receiver");
    assert!(impact["warnings"][0]["message"]
        .as_str()
        .unwrap()
        .contains("base"));
    let dead = query(root, &["dead-exports", file, "Label"]);
    assert_eq!(dead["results"][0]["importerCount"], 2, "{dead}");
}

#[test]
fn generic_base_class_call_is_definite() {
    let fixture = saved_fixture::materialize("symbols", "csharp-inheritance");
    let root = fixture.path();
    let file = "Shop/Box.cs";
    let impact = query(
        root,
        &[
            "symbols",
            file,
            "--mode",
            "signature-impact",
            "--symbol",
            "Store",
        ],
    );
    let sites = query(root, &["call-sites", file, "Store"]);
    for rows in [&impact["productionCallers"], &sites["callSites"]] {
        assert_eq!(callers(rows), [("Shop/BoxCall.cs", false)], "{rows}");
    }
}
