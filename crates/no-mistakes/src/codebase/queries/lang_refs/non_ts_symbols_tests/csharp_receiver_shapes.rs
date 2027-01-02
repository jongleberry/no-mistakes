use super::{call_val, caller_files, dead_row, dead_val, impact_val};

fn root() -> std::path::PathBuf {
    no_mistakes_invocation::RepoPath::resolve_os_path(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/symbols/csharp-receiver-shapes",
    )
}

#[test]
fn csharp_receiver_shapes_find_definite_calls_without_twins() {
    let root = root();
    let report = impact_val(&root, "Shop/Jar.cs", "Seal");
    let callers = report["productionCallers"].as_array().expect("callers");
    let definite: Vec<_> = callers
        .iter()
        .filter(|caller| caller.get("possible").is_none())
        .map(|caller| caller["file"].as_str().expect("file"))
        .collect();
    assert_eq!(
        definite,
        [
            "Shop/ChainField.cs",
            "Shop/ChainProperty.cs",
            "Shop/ForeachArray.cs",
            "Shop/ForeachEnumerable.cs",
            "Shop/ForeachList.cs",
            "Shop/ForeachTyped.cs",
            "Shop/IndexerArray.cs",
            "Shop/IndexerDictionary.cs",
            "Shop/IndexerList.cs",
            "Shop/NullConditionalChain.cs",
            "Shop/NullConditionalLocal.cs",
            "Shop/PartialFieldCalls.cs",
            "Shop/TargetTypedField.cs",
            "Shop/TargetTypedLocal.cs",
            "Shop/TargetTypedProperty.cs",
        ],
        "{report}"
    );
    let possible: Vec<_> = callers
        .iter()
        .filter(|caller| caller["possible"] == true)
        .map(|caller| caller["file"].as_str().expect("file"))
        .collect();
    assert_eq!(possible, ["Shop/UnknownDynamic.cs"], "{report}");
    for twin in [
        "Shop/ForeignJar.cs",
        "Shop/Shadowing.cs",
        "Shop/TwinForeign.cs",
        "Shop/TwinLid.cs",
    ] {
        assert!(
            !callers.iter().any(|caller| caller["file"] == twin),
            "{twin} leaked into {report}"
        );
    }
}

#[test]
fn csharp_receiver_shapes_share_call_site_and_dead_export_facts() {
    let root = root();
    let calls = call_val(&root, "Shop/Jar.cs", "Seal");
    let sites = caller_files(&calls["callSites"]);
    for file in [
        "Shop/ForeachList.cs",
        "Shop/IndexerList.cs",
        "Shop/ChainField.cs",
        "Shop/NullConditionalLocal.cs",
        "Shop/TargetTypedLocal.cs",
    ] {
        assert!(sites.contains(&file), "missing {file} in {calls}");
    }
    for twin in [
        "Shop/ForeignJar.cs",
        "Shop/Shadowing.cs",
        "Shop/TwinForeign.cs",
        "Shop/TwinLid.cs",
    ] {
        assert!(!sites.contains(&twin), "{twin} leaked into {calls}");
    }
    let unknown = calls["callSites"]
        .as_array()
        .expect("call sites")
        .iter()
        .find(|row| row["file"] == "Shop/UnknownDynamic.cs")
        .unwrap_or_else(|| panic!("missing unknown receiver in {calls}"));
    assert_eq!(unknown["possible"], true);

    let dead = dead_val(&root, "Shop/Jar.cs", &["Seal"]);
    let row = dead_row(&dead, "Seal");
    assert_eq!(row["referenced"], true, "{dead}");
    assert_eq!(dead["anyDead"], false, "{dead}");
}
