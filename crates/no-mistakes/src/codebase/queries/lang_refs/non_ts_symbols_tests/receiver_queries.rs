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

#[test]
fn native_receiver_queries_completed_tasks_and_alias_scope() {
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/symbols/receiver-values",
    );
    for (file, name) in [
        ("Shop/Glaze.cs", "Full"),
        ("Shop/Glaze.cs", "Named"),
        ("Shop/Cup.cs", "Scoped"),
    ] {
        assert_eq!(
            caller_files(&impact_val(&root, file, name)["productionCallers"]),
            ["Shop/Completed.cs"]
        );
        assert_eq!(
            caller_files(&super::call_val(&root, file, name)["callSites"]),
            ["Shop/Completed.cs"]
        );
        assert_eq!(
            super::dead_row(&super::dead_val(&root, file, &[name]), name)["referenced"],
            true
        );
    }
    assert!(
        caller_files(&impact_val(&root, "Shop/Bowl.cs", "Scoped")["productionCallers"]).is_empty()
    );
}

#[test]
fn native_receiver_queries_nested_owner_and_warnings() {
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/symbols/native-receivers",
    );
    for (file, name, caller) in [
        (
            "Forge/Sources/Forge/Weight.swift",
            "weight",
            "Forge/Sources/Forge/Scale.swift",
        ),
        (
            "Forge/Sources/Forge/Air.swift",
            "air",
            "Forge/Sources/Forge/PumpAir.swift",
        ),
        (
            "Forge/Sources/Forge/Shell.swift",
            "density",
            "Forge/Sources/Forge/Weigh.swift",
        ),
        (
            "Forge/Sources/Forge/Bellows.swift",
            "flow",
            "Forge/Sources/Forge/Output.swift",
        ),
    ] {
        let impact = impact_val(&root, file, name);
        let calls = super::call_val(&root, file, name);
        for rows in [&impact["productionCallers"], &calls["callSites"]] {
            assert_eq!(caller_files(rows), [caller], "{name}: {rows}");
            assert_eq!(rows[0]["possible"], true);
        }
        let dead = super::dead_val(&root, file, &[name]);
        assert_eq!(super::dead_row(&dead, name)["uncertain"], true);
    }
    let mut args = super::symbol_args(&root, "Forge/Sources/Forge/Bellows.swift");
    args.mode = super::SymbolsMode::SignatureImpact;
    args.symbol = Some("pressure".into());
    for format in [super::Format::Human, super::Format::Md] {
        let mut output = Vec::new();
        super::super::symbols::write_symbols(&args, format, &mut output).unwrap();
        let text = String::from_utf8(output).unwrap();
        assert!(
            text.contains("implicit-self") && text.contains("ambiguous-member"),
            "{text}"
        );
    }
}

#[test]
fn native_receiver_queries_null_arms_keep_definite_references() {
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/symbols/receiver-values",
    );
    let file = "Shop/Glaze.cs";
    let names = ["ConditionalNull", "CoalescedNull", "SwitchNull"];
    let dead = super::dead_val(&root, file, &names);
    for name in names {
        let impact = impact_val(&root, file, name);
        let calls = super::call_val(&root, file, name);
        for rows in [&impact["productionCallers"], &calls["callSites"]] {
            assert_eq!(caller_files(rows), ["Shop/NullArms.cs"], "{name}");
            assert!(rows[0].get("possible").is_none(), "{name}: {rows}");
        }
        assert_eq!(super::dead_row(&dead, name)["referenced"], true);
    }
}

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
                    name != "Parameter",
                    "{name}: {row}"
                );
            }
        }
        let status = if name == "Parameter" {
            "referenced"
        } else {
            "uncertain"
        };
        assert_eq!(super::dead_row(&dead, name)[status], true, "{name}: {dead}");
    }
}
