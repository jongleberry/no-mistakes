use super::{call_val, impact_val};
use serde_json::Value;
use std::path::PathBuf;

fn fixture_root() -> PathBuf {
    no_mistakes_invocation::RepoPath::resolve_os_path(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/symbols/csharp-receiver-review",
    )
}

fn caller<'a>(report: &'a Value, file: &str) -> Option<&'a Value> {
    report["productionCallers"]
        .as_array()
        .expect("callers")
        .iter()
        .find(|row| row["file"] == file)
}

fn definite(report: &Value, file: &str) {
    let row = caller(report, file).unwrap_or_else(|| panic!("missing {file} in {report}"));
    assert!(
        row.get("possible").is_none(),
        "{file} is not definite: {report}"
    );
}

fn possible(report: &Value, file: &str) {
    let row = caller(report, file).unwrap_or_else(|| panic!("missing {file} in {report}"));
    assert_eq!(row["possible"], true, "{file} is not possible: {report}");
}

fn absent(report: &Value, file: &str) {
    assert!(
        caller(report, file).is_none(),
        "{file} leaked into {report}"
    );
}

#[test]
fn csharp_pattern_variables_are_definite_without_sharing_switch_scopes() {
    let root = fixture_root();
    let report = impact_val(&root, "Shop/Jar.cs", "Seal");
    definite(&report, "Shop/PatternCallers.cs");
    definite(&report, "Shop/PatternCaseCaller.cs");
    absent(&report, "Shop/SwitchScopeCollision.cs");

    let calls = call_val(&root, "Shop/Jar.cs", "Seal");
    let row = calls["callSites"]
        .as_array()
        .expect("call sites")
        .iter()
        .find(|row| row["file"] == "Shop/PatternCallers.cs")
        .unwrap_or_else(|| panic!("missing pattern call site in {calls}"));
    assert!(row.get("possible").is_none(), "{calls}");
}

#[test]
fn csharp_unreadable_receivers_are_possible_not_definite_or_omitted() {
    let root = fixture_root();
    let report = impact_val(&root, "Shop/Jar.cs", "Seal");
    possible(&report, "Shop/UnreadableNameFallback.cs");
    possible(&report, "Shop/ExternalFactoryCaller.cs");

    let calls = call_val(&root, "Shop/Jar.cs", "Seal");
    for file in [
        "Shop/UnreadableNameFallback.cs",
        "Shop/ExternalFactoryCaller.cs",
    ] {
        let row = calls["callSites"]
            .as_array()
            .expect("call sites")
            .iter()
            .find(|row| row["file"] == file)
            .unwrap_or_else(|| panic!("missing {file} in {calls}"));
        assert_eq!(row["possible"], true, "{file}: {calls}");
    }
}

#[test]
fn csharp_nested_block_namespaces_keep_the_inner_namespace() {
    let root = fixture_root();
    let report = impact_val(&root, "Shop/Nested/InnerJar.cs", "NestSeal");
    definite(&report, "Shop/Nested/NestedNamespaceCaller.cs");
    let callers = report["productionCallers"].as_array().expect("callers");
    assert_eq!(callers.len(), 1, "{report}");
}

#[test]
fn csharp_object_creation_property_reads_and_method_groups_are_callers() {
    let root = fixture_root();
    let label = impact_val(&root, "Shop/Jar.cs", "Label");
    definite(&label, "Shop/ObjectCreationAccess.cs");
    let seal = impact_val(&root, "Shop/Jar.cs", "Seal");
    definite(&seal, "Shop/ObjectCreationAccess.cs");
}

#[test]
fn csharp_readable_external_receivers_are_not_callers() {
    let root = fixture_root();
    for name in ["Add", "Flush", "WriteLine"] {
        let report = impact_val(&root, "Shop/Jar.cs", name);
        assert!(
            report["productionCallers"]
                .as_array()
                .expect("callers")
                .is_empty(),
            "{name}: {report}"
        );
    }
}

#[test]
fn csharp_array_receivers_are_not_their_element_type() {
    let root = fixture_root();
    for name in ["Clone", "ToString"] {
        let report = impact_val(&root, "Shop/Jar.cs", name);
        assert!(
            report["productionCallers"]
                .as_array()
                .expect("callers")
                .is_empty(),
            "{name}: {report}"
        );
    }
}

#[test]
fn csharp_dictionary_foreach_reads_values_through_key_value_pair() {
    let root = fixture_root();
    let seal = impact_val(&root, "Shop/Jar.cs", "Seal");
    definite(&seal, "Shop/DictionaryForeach.cs");
    let to_string = impact_val(&root, "Shop/Jar.cs", "ToString");
    assert!(
        to_string["productionCallers"]
            .as_array()
            .expect("callers")
            .is_empty(),
        "{to_string}"
    );
}

#[test]
fn csharp_comments_do_not_shift_declarator_or_foreach_children() {
    let root = fixture_root();
    let report = impact_val(&root, "Shop/Jar.cs", "Seal");
    definite(&report, "Shop/CommentedDeclarators.cs");
    definite(&report, "Shop/CommentedForeach.cs");
}

#[test]
fn csharp_self_referencing_tuple_field_does_not_abort_analysis() {
    let root = fixture_root();
    let report = impact_val(&root, "Shop/Jar.cs", "Seal");
    assert_eq!(report["definition"]["file"], "Shop/Jar.cs", "{report}");
}

mod framework_tests;
mod regression_tests;
mod typed_declaration_tests;
