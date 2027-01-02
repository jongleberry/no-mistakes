use super::{absent, call_val, definite, fixture_root, impact_val, possible};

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

#[test]
fn receiver_regression_generic_factory_with_external_new_argument() {
    let root = fixture_root();
    let jar = impact_val(&root, "Shop/Jar.cs", "Seal");
    possible(&jar, "Shop/GenericFactoryCaller.cs");
    let lid = impact_val(&root, "Shop/Lid.cs", "Seal");
    possible(&lid, "Shop/GenericFactoryCaller.cs");
    let calls = call_val(&root, "Shop/Jar.cs", "Seal");
    let row = calls["callSites"]
        .as_array()
        .expect("call sites")
        .iter()
        .find(|row| row["file"] == "Shop/GenericFactoryCaller.cs")
        .unwrap_or_else(|| panic!("missing generic factory call site in {calls}"));
    assert_eq!(row["possible"], true, "{calls}");
}
