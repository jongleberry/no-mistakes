use super::*;
use std::collections::BTreeSet;

fn selected(file: &str) -> BTreeSet<String> {
    let fixture = saved_fixture::materialize("test-plan", "dotnet-visibility");
    plan_files(fixture.path(), file)
}

fn plan_files(root: &Path, file: &str) -> BTreeSet<String> {
    let output = run(&[
        "tests",
        "plan",
        "dotnet",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        file,
        "--full-suite-threshold=off",
        "--json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(plan["fallback_triggered"], false);
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn private_types_stay_local_but_partial_parts_share_members() {
    assert_eq!(
        selected("Specs/Hidden.cs"),
        ["Specs/Hidden.cs".to_owned()].into()
    );
    assert!(selected("Specs/First.cs").contains("Specs/Second.cs"));
    assert!(selected("Specs/Second.cs").contains("Specs/First.cs"));
}

#[test]
fn only_the_namespace_declaration_name_is_masked() {
    let tests = selected("Specs/App.cs");
    assert!(!tests.contains("Specs/Header.cs"));
    assert!(!tests.contains("Specs/Block.cs"));
    assert!(tests.contains("Specs/Qualified.cs"));
    assert!(tests.contains("Specs/Alias.cs"));
}

#[test]
fn a_linked_source_cannot_bridge_unrelated_compilations() {
    let tests = selected("Specs/Hook.cs");
    assert!(tests.contains("Specs/Local.cs"));
    assert!(!tests.contains("Other/Consumer.cs"));
    let shared = selected("Lib/Shared.cs");
    assert!(shared.contains("Specs/Local.cs"));
    assert!(shared.contains("Other/Consumer.cs"));
    assert!(selected("Lib/Hook.cs").contains("Other/Consumer.cs"));
}

#[test]
fn unresolved_project_reference_keeps_the_wider_plan() {
    let fixture = saved_fixture::materialize("test-plan", "dotnet-visibility");
    let root = fixture.path();
    std::fs::copy(
        root.join("Uncertain.csproj.sample"),
        root.join("Other/Other.csproj"),
    )
    .unwrap();
    assert!(plan_files(root, "Specs/Hook.cs").contains("Other/Consumer.cs"));
}

#[test]
fn nested_partial_without_access_inherits_the_other_parts_public_visibility() {
    let fixture = saved_fixture::materialize("test-plan", "dotnet-visibility");
    let root = fixture.path();
    // Outer alone can connect the files. Check the actual member index too.
    let output = run(&[
        "symbols",
        "--root",
        root.to_str().unwrap(),
        "Specs/More.cs",
        "--json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let exports = report["files"][0]["exports"].as_array().unwrap();
    for name in ["Inner", "Limit", "ReadLimit"] {
        assert!(
            exports.iter().any(|entry| entry["name"] == name),
            "{report}"
        );
    }
    assert!(plan_files(root, "Specs/More.cs").contains("Specs/UsesInner.cs"));
}

#[test]
fn later_route_path_through_the_same_linked_source_keeps_the_consumer() {
    let fixture = saved_fixture::materialize("test-plan", "dotnet-visibility");
    let root = fixture.path();
    std::fs::copy(root.join("Relay.cs.sample"), root.join("Specs/Relay.cs")).unwrap();
    std::fs::copy(root.join("Shared.cs.sample"), root.join("Lib/Shared.cs")).unwrap();
    // Hook -> Shared is native. Hook -> Relay -> Shared crosses a route edge.
    for changed in ["Specs/Relay.cs", "Specs/Hook.cs"] {
        assert!(
            plan_files(root, changed).contains("Other/Consumer.cs"),
            "{changed}"
        );
    }
}
