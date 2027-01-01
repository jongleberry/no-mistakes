use super::{caller_files, impact_val};

#[test]
fn native_receiver_queries_keep_possible_uses() {
    for (fixture, file, names, caller) in [
        (
            "receiver-values",
            "Shop/Bowl.cs",
            &["Fluent", "Conditional", "Fallback"][..],
            "Shop/Worker.cs",
        ),
        (
            "receiver-values",
            "Shop/Cup.cs",
            &["Conditional", "Fallback"],
            "Shop/Worker.cs",
        ),
        (
            "receiver-values",
            "Shop/Glaze.cs",
            &[
                "Polish", "Plain", "Instance", "Static", "Delayed", "Deferred",
            ],
            "Shop/Glaze.Part.cs",
        ),
        (
            "native-receivers",
            "Forge/Sources/Forge/Heated.swift",
            &["temperature"],
            "Forge/Sources/Forge/Ready.swift",
        ),
    ] {
        let root = no_mistakes_invocation::RepoPath::resolve_os_path(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
            &format!("../../fixtures/symbols/{fixture}"),
        );
        let dead = super::dead_val(&root, file, names);
        for &name in names {
            let impact = impact_val(&root, file, name);
            let calls = super::call_val(&root, file, name);
            for rows in [&impact["productionCallers"], &calls["callSites"]] {
                assert!(
                    rows.as_array()
                        .unwrap()
                        .iter()
                        .any(|row| row["file"] == caller && row["possible"] == true),
                    "{file} {name}: {rows}"
                );
            }
            assert_eq!(
                super::dead_row(&dead, name)["uncertain"],
                true,
                "{name}: {dead}"
            );
        }
    }
}

#[test]
fn native_receiver_queries_distinguish_deletion_risk_from_callers() {
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/symbols/receiver-values",
    );
    let file = "Shop/Bowl.cs";
    let name = "OtherResult";
    let calls = super::call_val(&root, file, name);
    assert!(caller_files(&calls["callSites"]).is_empty());
    let dead = super::dead_val(&root, file, &[name]);
    assert_eq!(super::dead_row(&dead, name)["uncertain"], true);
}
