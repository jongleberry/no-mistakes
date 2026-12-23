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
            "plan",
            "dotnet",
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
            &["tests", "plan", "dotnet", "--changed-file", changed, "--format", "commands"],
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
