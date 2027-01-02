use super::{caller_files, impact_val};

#[test]
fn native_receiver_queries_linked_compilations() {
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/symbols/linked-receivers",
    );
    let file = "Shared.cs";
    let names = [
        "Branch",
        "Hidden",
        "Field",
        "Sibling",
        "Qualified",
        "Configured",
        "Instance",
        "Pending",
        "Completed",
        "Parameter",
        "Wrapped",
    ];
    let dead = super::dead_val(&root, file, &names);
    // Signature impact accepts only exported members.
    assert_eq!(super::dead_row(&dead, "Hidden")["uncertain"], true);
    for name in names.into_iter().filter(|name| *name != "Hidden") {
        let impact = impact_val(&root, file, name);
        let calls = super::call_val(&root, file, name);
        for rows in [&impact["productionCallers"], &calls["callSites"]] {
            if name == "Wrapped" {
                assert!(caller_files(rows).is_empty(), "{rows}");
                continue;
            }
            assert_eq!(
                caller_files(rows),
                ["East/Use.cs", "West/Use.cs"],
                "{name}: {rows}"
            );
            for row in rows.as_array().unwrap() {
                assert_eq!(
                    row["possible"] == true,
                    !matches!(name, "Field" | "Parameter"),
                    "{name}: {row}"
                );
            }
        }
        let status = if matches!(name, "Field" | "Parameter") {
            "referenced"
        } else {
            "uncertain"
        };
        assert_eq!(super::dead_row(&dead, name)[status], true, "{name}: {dead}");
    }
}
