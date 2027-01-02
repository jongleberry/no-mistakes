use super::{call_val, caller_files, dead_row, dead_val, impact_val};
use std::path::PathBuf;

fn fixture_root() -> PathBuf {
    no_mistakes_invocation::RepoPath::resolve_os_path(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/symbols/csharp-receiver-gaps",
    )
}

#[test]
fn csharp_stored_completed_task_uses_generic_arg_and_follows_values() {
    let root = fixture_root();
    let vessel_coat = impact_val(&root, "Shop/Vessel.cs", "Coat");
    let callers = &vessel_coat["productionCallers"];
    assert_eq!(caller_files(callers), ["Shop/StoredGenericTask.cs"]);
    assert_eq!(callers[0]["possible"], true);
    assert_eq!(
        dead_row(&dead_val(&root, "Shop/Vessel.cs", &["Coat"]), "Coat")["uncertain"],
        true
    );

    let goblet_impact = impact_val(&root, "Shop/Goblet.cs", "Coat");
    assert!(caller_files(&goblet_impact["productionCallers"]).is_empty());
    let goblet_calls = call_val(&root, "Shop/Goblet.cs", "Coat");
    assert!(caller_files(&goblet_calls["callSites"]).is_empty());
    let goblet_dead = dead_val(&root, "Shop/Goblet.cs", &["Coat"]);
    let goblet_row = dead_row(&goblet_dead, "Coat");
    assert_eq!(goblet_row["referenced"], false);
    assert!(goblet_row.get("uncertain").is_none());

    let names = [
        "StoredArg",
        "StoredParam",
        "StoredDeclared",
        "StoredFactory",
    ];
    let dead = dead_val(&root, "Shop/Vessel.cs", &names);
    for name in names {
        let impact = impact_val(&root, "Shop/Vessel.cs", name);
        let calls = call_val(&root, "Shop/Vessel.cs", name);
        for rows in [&impact["productionCallers"], &calls["callSites"]] {
            assert_eq!(
                caller_files(rows),
                ["Shop/StoredExistingTask.cs"],
                "{name}: {rows}"
            );
            assert_eq!(rows[0]["possible"], true, "{name}: {rows}");
        }
        assert_eq!(dead_row(&dead, name)["uncertain"], true, "{name}: {dead}");
    }
}

#[test]
fn csharp_awaited_nullable_tasks_preserve_result_type() {
    let root = fixture_root();
    let definite = ["NullableTask", "NullableValueTask", "NullableQualifiedTask"];
    let possible = ["NullableFactoryTask", "NullableValueFactoryTask"];
    let all = [
        "NullableTask",
        "NullableValueTask",
        "NullableQualifiedTask",
        "NullableFactoryTask",
        "NullableValueFactoryTask",
    ];
    let dead = dead_val(&root, "Shop/Vessel.cs", &all);
    for name in definite {
        let impact = impact_val(&root, "Shop/Vessel.cs", name);
        let calls = call_val(&root, "Shop/Vessel.cs", name);
        for rows in [&impact["productionCallers"], &calls["callSites"]] {
            assert_eq!(
                caller_files(rows),
                ["Shop/NullableTasks.cs"],
                "{name}: {rows}"
            );
            assert!(rows[0].get("possible").is_none(), "{name}: {rows}");
        }
        assert_eq!(dead_row(&dead, name)["referenced"], true, "{name}: {dead}");
    }
    for name in possible {
        let impact = impact_val(&root, "Shop/Vessel.cs", name);
        let calls = call_val(&root, "Shop/Vessel.cs", name);
        for rows in [&impact["productionCallers"], &calls["callSites"]] {
            assert_eq!(
                caller_files(rows),
                ["Shop/NullableTasks.cs"],
                "{name}: {rows}"
            );
            assert_eq!(rows[0]["possible"], true, "{name}: {rows}");
        }
        assert_eq!(dead_row(&dead, name)["uncertain"], true, "{name}: {dead}");
    }
}

#[test]
fn csharp_sibling_wrapped_constructors_retain_every_branch() {
    let root = fixture_root();
    for file in ["Shop/Vessel.cs", "Shop/Goblet.cs"] {
        let impact = impact_val(&root, file, "Seal");
        assert_eq!(
            caller_files(&impact["productionCallers"]),
            ["Shop/SiblingWrapped.cs"],
            "{file}: {impact}"
        );
        assert_eq!(impact["productionCallers"][0]["possible"], true, "{impact}");
        let calls = call_val(&root, file, "Seal");
        assert_eq!(
            caller_files(&calls["callSites"]),
            ["Shop/SiblingWrapped.cs"],
            "{file}: {calls}"
        );
        assert_eq!(calls["callSites"][0]["possible"], true, "{calls}");
        let dead = dead_val(&root, file, &["Seal"]);
        assert_eq!(dead_row(&dead, "Seal")["uncertain"], true, "{file}: {dead}");
    }
}

#[test]
fn csharp_verbatim_parameter_alias_keeps_certain_caller() {
    let root = fixture_root();
    let names = ["VerbatimRead", "VerbatimAlias"];
    let dead = dead_val(&root, "Shop/Vessel.cs", &names);
    for name in names {
        let impact = impact_val(&root, "Shop/Vessel.cs", name);
        let calls = call_val(&root, "Shop/Vessel.cs", name);
        for rows in [&impact["productionCallers"], &calls["callSites"]] {
            assert_eq!(
                caller_files(rows),
                ["Shop/VerbatimAlias.cs"],
                "{name}: {rows}"
            );
            assert!(rows[0].get("possible").is_none(), "{name}: {rows}");
        }
        assert_eq!(dead_row(&dead, name)["referenced"], true, "{name}: {dead}");
    }
}

#[test]
fn csharp_namespace_qualified_static_factory_infers_receiver() {
    let root = fixture_root();
    let names = ["Polish", "GlobalPolish", "GenericPolish"];
    let dead = dead_val(&root, "Shop/Vessel.cs", &names);
    for name in names {
        let impact = impact_val(&root, "Shop/Vessel.cs", name);
        let calls = call_val(&root, "Shop/Vessel.cs", name);
        for rows in [&impact["productionCallers"], &calls["callSites"]] {
            assert_eq!(
                caller_files(rows),
                ["Shop/QualifiedFactory.cs"],
                "{name}: {rows}"
            );
            assert_eq!(rows[0]["possible"], true, "{name}: {rows}");
        }
        assert_eq!(dead_row(&dead, name)["uncertain"], true, "{name}: {dead}");
    }
    let ignored_impact = impact_val(&root, "Shop/Vessel.cs", "NotStatic");
    assert_eq!(
        caller_files(&ignored_impact["productionCallers"]),
        ["Shop/QualifiedFactory.cs"]
    );
    assert_eq!(ignored_impact["productionCallers"][0]["possible"], true);
    let ignored_calls = call_val(&root, "Shop/Vessel.cs", "NotStatic");
    assert_eq!(
        caller_files(&ignored_calls["callSites"]),
        ["Shop/QualifiedFactory.cs"]
    );
    assert_eq!(ignored_calls["callSites"][0]["possible"], true);
    let ignored_dead = dead_val(&root, "Shop/Vessel.cs", &["NotStatic"]);
    assert_eq!(dead_row(&ignored_dead, "NotStatic")["uncertain"], true);
}
