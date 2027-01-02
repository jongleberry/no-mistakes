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

#[test]
fn receiver_regression_global_import_in_another_file() {
    let report = impact_val(&fixture_root(), "Shop/Crate.cs", "Pack");
    definite(&report, "Shop/Imported.cs");
}

#[test]
fn receiver_regression_linked_project_import() {
    let report = impact_val(&fixture_root(), "Dispatch/Parcel.cs", "Send");
    definite(&report, "Shop/Linked.cs");
}

#[test]
fn receiver_regression_qualified_static_calls() {
    let report = impact_val(&fixture_root(), "Shop/Tools.cs", "Close");
    definite(&report, "Shop/Qualified.cs");
    definite(&report, "Shop/Program.cs");
    possible(&report, "Shop/UnknownStatic.cs");
}

#[test]
fn receiver_regression_nested_static_call() {
    let report = impact_val(&fixture_root(), "Shop/Tools.cs", "Lock");
    definite(&report, "Shop/NestedStatic.cs");
    definite(&report, "Shop/Qualified.cs");
}

#[test]
fn receiver_regression_non_invoked_reads() {
    let report = impact_val(&fixture_root(), "Shop/Jar.cs", "Label");
    for name in [
        "StaticProperty",
        "FieldRead",
        "IndexerRead",
        "ConditionalRead",
        "CastRead",
    ] {
        definite(&report, &format!("Shop/{name}.cs"));
    }
}

#[test]
fn receiver_regression_method_group() {
    let report = impact_val(&fixture_root(), "Shop/Jar.cs", "Seal");
    definite(&report, "Shop/ChainGroup.cs");
}

#[test]
fn receiver_regression_unknown_reads() {
    let report = impact_val(&fixture_root(), "Shop/Jar.cs", "Label");
    for name in [
        "FactoryRead",
        "UnknownChain",
        "UnknownRead",
        "DynamicChain",
        "DictionaryTuple",
    ] {
        possible(&report, &format!("Shop/{name}.cs"));
    }
}

#[test]
fn receiver_regression_nested_switch_scopes() {
    let root = fixture_root();
    let lid = impact_val(&root, "Shop/Lid.cs", "Seal");
    let jar = impact_val(&root, "Shop/Jar.cs", "Seal");
    for name in ["SwitchBlocks", "SwitchLambdas"] {
        let file = format!("Shop/{name}.cs");
        definite(&lid, &file);
        absent(&jar, &file);
    }
}

#[test]
fn receiver_regression_comments_inside_access() {
    let report = impact_val(&fixture_root(), "Shop/Jar.cs", "Seal");
    for name in [
        "CommentedBinding",
        "CommentedName",
        "CommentedReceiver",
        "CommentedChain",
    ] {
        definite(&report, &format!("Shop/{name}.cs"));
    }
}

#[test]
fn receiver_regression_scoped_aliases_keep_same_named_types_distinct() {
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
        "fixtures/native-invocation-identities/dotnet",
    );
    let risky = impact_val(&root, "src/App/RiskyApi.cs", "Run");
    definite(&risky, "src/App/Service.cs");
    definite(&risky, "src/App/NamespaceUsings.cs");
    definite(&risky, "src/App/SyntaxGaps.cs");
    let safe = impact_val(&root, "src/App/SafeApi.cs", "Run");
    definite(&safe, "src/App/NamespaceUsings.cs");
    absent(&safe, "src/App/SyntaxGaps.cs");
    let send = impact_val(&root, "src/App/RiskyApi.cs", "Send");
    definite(&send, "src/App/Service.cs");
}

#[test]
fn receiver_regression_global_aliases_in_linked_compilations() {
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/symbols/linked-compilations",
    );
    for file in ["A/Target.cs", "B/Target.cs"] {
        let report = impact_val(&root, file, "Run");
        possible(&report, "Caller.cs");
    }
}
