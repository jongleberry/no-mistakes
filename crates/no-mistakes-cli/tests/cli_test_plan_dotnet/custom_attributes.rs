use super::{saved_fixture, stdout};
use serde_json::{json, Value};
use std::path::Path;
use std::process::Command;

// An empty PATH entry keeps a local .NET SDK out, so discovery is static.
fn output(root: &Path, args: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .env("PATH", root)
        .args(args)
        .arg("--root")
        .arg(root)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    stdout(&output)
}

fn plan(root: &Path, changed: &str) -> Value {
    let report: Value = serde_json::from_str(&output(
        root,
        &[
            "tests",
            "plan", "dotnet",
            "--full-suite-threshold=off",
            "--changed-file",
            changed,
            "--json",
        ],
    ))
    .unwrap();
    let tests: Vec<_> = report["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| {
            json!([
                test["test_file"],
                test["full_suite"],
                test["full_suite_reason"]
            ])
        })
        .collect();
    json!({
        "changed": changed,
        "selected": tests,
        "commands": output(
            root,
            &["tests", "plan", "dotnet", "--full-suite-threshold=off", "--changed-file", changed, "--format", "commands"],
        )
        .lines()
        .collect::<Vec<_>>(),
    })
}

#[test]
fn custom_test_attributes_and_scenarios() {
    let root = saved_fixture::materialize("test-plan", "dotnet-custom-test-attributes");
    let dependents = output(
        root.path(),
        &["dependents", "src/Shop/Price.cs", "--format", "paths"],
    );
    let report = json!({
        "source": plan(root.path(), "src/Shop/Price.cs"),
        "one_fact_class": plan(root.path(), "tests/Shop.Specs/RoundingTests.cs"),
        "shared_attribute": plan(root.path(), "tests/Shop.Testing/LiveAttribute.cs"),
        "dependents": dependents.lines().collect::<Vec<_>>(),
    });
    insta::assert_snapshot!(
        "custom_test_attributes",
        serde_json::to_string_pretty(&report).unwrap()
    );
}

fn dependents(root: &Path) -> Vec<String> {
    output(
        root,
        &["dependents", "src/Shop/Price.cs", "--format", "paths"],
    )
    .lines()
    .map(str::to_owned)
    .collect()
}

// `check` exits non-zero when it has findings, so its status is not asserted.
fn forbidden_findings(root: &Path) -> Vec<Value> {
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .env("PATH", root)
        .args(["check", "--format", "json", "--root"])
        .arg(root)
        .output()
        .unwrap();
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    report
        .as_object()
        .unwrap()
        .values()
        .filter_map(Value::as_array)
        .flatten()
        .filter(|finding| finding["rule"] == "forbidden-dependencies")
        .cloned()
        .collect()
}

#[test]
fn steps_in_a_library_run_the_feature_project_whole() {
    let root = saved_fixture::materialize("test-plan", "dotnet-feature-library");
    let report = plan(root.path(), "src/Shop/Price.cs");
    assert_eq!(
        report["commands"],
        json!([
            "dotnet test tests/Shop.Plain/Shop.Plain.csproj --no-restore --filter 'FullyQualifiedName~PlainSmokeTests'",
            "dotnet test tests/Shop.Specs/Shop.Specs.csproj --no-restore",
        ])
    );
    insta::assert_snapshot!(
        "steps_in_a_library",
        serde_json::to_string_pretty(&report).unwrap()
    );
}

// A hook attribute is not a test, and a declared name stays in the scope of
// the project that declares it. Production code must not become a test.
#[test]
fn declared_attribute_names_do_not_reach_unrelated_projects() {
    for (fixture, expected) in [
        (
            "dotnet-hook-attribute",
            vec!["tests/Orders.Tests/OrderTests.cs"],
        ),
        (
            "dotnet-attribute-scope",
            vec![
                "tests/Billing.Tests/BillingTests.cs",
                "tests/Orders.Tests/OrderTests.cs",
            ],
        ),
    ] {
        let root = saved_fixture::materialize("test-plan", fixture);
        let dependents = dependents(root.path());
        let findings = forbidden_findings(root.path());
        assert_eq!(dependents, expected, "{fixture}");
        assert_eq!(findings, Vec::<Value>::new(), "{fixture}");
        let report = json!({
            "source": plan(root.path(), "src/Shop/Price.cs"),
            "dependents": dependents,
            "findings": findings,
        });
        insta::assert_snapshot!(fixture, serde_json::to_string_pretty(&report).unwrap());
    }
}

// Scenarios have no class, so the `.feature` file itself selects a project whose
// steps come from another one.
#[test]
fn feature_files_select_a_project_without_step_definitions() {
    let root = saved_fixture::materialize("test-plan", "dotnet-feature-only");
    let whole = json!(["dotnet test tests/Shop.Specs/Shop.Specs.csproj --no-restore"]);
    let mut plans = Vec::new();
    for (changed, commands) in [
        ("src/Shop/Price.cs", whole.clone()),
        ("tests/Shop.Steps/PriceSteps.cs", whole.clone()),
        ("tests/Shop.Specs/Price.feature", whole.clone()),
        ("tests/Shop.Specs/Hooks.cs", whole),
        ("src/Other/Unrelated.cs", json!([])),
        ("src/Shop.Docs/Notes.feature", json!([])),
    ] {
        let report = plan(root.path(), changed);
        assert_eq!(report["commands"], commands, "{changed}");
        plans.push(report);
    }
    let dependents = dependents(root.path());
    assert_eq!(dependents, ["tests/Shop.Specs/Price.feature"]);
    let report = json!({ "plans": plans, "dependents": dependents });
    insta::assert_snapshot!(
        "feature_files_only",
        serde_json::to_string_pretty(&report).unwrap()
    );
}

#[test]
fn a_direct_feature_edit_runs_its_project() {
    let root = saved_fixture::materialize("test-plan", "dotnet-custom-test-attributes");
    let report = plan(root.path(), "tests/Shop.Scenarios/Checkout.feature");
    assert_eq!(
        report["commands"],
        json!(["dotnet test tests/Shop.Scenarios/Shop.Scenarios.csproj --no-restore"])
    );
    insta::assert_snapshot!(
        "direct_feature_edit",
        serde_json::to_string_pretty(&report).unwrap()
    );
}

#[test]
fn generic_test_attributes_keep_their_classes() {
    let root = saved_fixture::materialize("test-plan", "dotnet-custom-test-attributes");
    let report = plan(root.path(), "src/Shop/Price.cs");
    let commands = report["commands"].to_string();
    for class in ["GenericCasesTests", "NUnitCasesTests"] {
        assert!(
            commands.contains(&format!("FullyQualifiedName~{class}")),
            "{commands}"
        );
    }
}
