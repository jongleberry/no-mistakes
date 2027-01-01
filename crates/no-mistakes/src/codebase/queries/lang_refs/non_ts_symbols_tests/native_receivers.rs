use super::{caller_files, impact_val};

#[test]
fn native_receiver_impact_keeps_generic_partial_factory_and_extension_uses() {
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/symbols/native-receivers",
    );
    let stamp = impact_val(&root, "Kiln/IClay.cs", "Stamp");
    let callers = &stamp["productionCallers"];
    assert_eq!(caller_files(callers), ["Kiln/Tray.cs", "Kiln/Turn.cs"]);
    assert!(callers[0].get("possible").is_none());
    assert_eq!(callers[1]["possible"], true);
    assert_eq!(
        caller_files(&stamp["suggestedTests"]),
        ["Checks/WheelTests.cs"]
    );
    assert_eq!(stamp["suggestedTests"][0]["depth"], 2);
    let dry = impact_val(&root, "Kiln/IClay.cs", "Dry");
    assert_eq!(
        caller_files(&dry["productionCallers"]),
        ["Kiln/Rack.cs", "Kiln/Tray.cs"]
    );
    assert_eq!(dry["productionCallers"][0]["possible"], true);
    assert_eq!(dry["warnings"][0]["type"], "inferred-receiver");
    let slip = impact_val(&root, "Kiln/Slip.cs", "Dry");
    assert!(caller_files(&slip["productionCallers"]).is_empty());
    let pressure = impact_val(&root, "Forge/Sources/Forge/Bellows.swift", "pressure");
    assert_eq!(
        caller_files(&pressure["productionCallers"]),
        ["Forge/Sources/Forge/Pump.swift"]
    );
    assert_eq!(pressure["productionCallers"][0]["possible"], true);
    assert_eq!(pressure["warnings"][0]["type"], "implicit-self");
    assert_eq!(pressure["warnings"][1]["type"], "ambiguous-member");
    let gauge = impact_val(&root, "Forge/Sources/Forge/Gauge.swift", "pressure");
    assert!(caller_files(&gauge["productionCallers"]).is_empty());
}

#[test]
fn native_receiver_impact_follows_initializer_values_only() {
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/symbols/native-receivers",
    );
    let vessel = impact_val(&root, "Kiln/Vessel.cs", "Coat");
    let callers = &vessel["productionCallers"];
    assert_eq!(
        caller_files(callers),
        [
            "Kiln/Awaited.cs",
            "Kiln/AwaitedGeneric.cs",
            "Kiln/AwaitedLocal.cs",
            "Kiln/AwaitedParameter.cs",
            "Kiln/AwaitedValue.cs",
            "Kiln/Cast.cs",
            "Kiln/CastSame.cs",
            "Kiln/Choice.cs",
            "Kiln/Converted.cs",
            "Kiln/Fallback.cs",
            "Kiln/Forgiven.cs",
            "Kiln/Grouped.cs",
            "Kiln/Mixed.cs",
            "Kiln/MixedFallback.cs",
            "Kiln/MixedParameter.cs",
        ]
    );
    for caller in callers.as_array().unwrap() {
        let file = caller["file"].as_str().unwrap();
        if file.starts_with("Kiln/Mixed") || file == "Kiln/AwaitedLocal.cs" {
            assert_eq!(caller["possible"], true, "{file}");
        } else {
            assert!(caller.get("possible").is_none(), "{file}");
        }
    }
    let goblet = impact_val(&root, "Kiln/Goblet.cs", "Coat");
    assert_eq!(
        caller_files(&goblet["productionCallers"]),
        [
            "Kiln/Mixed.cs",
            "Kiln/MixedFallback.cs",
            "Kiln/MixedParameter.cs",
            "Kiln/WrappedFactory.cs",
        ]
    );
    for caller in goblet["productionCallers"].as_array().unwrap() {
        assert_eq!(caller["possible"], true);
    }
    assert!(goblet["warnings"][0]["message"]
        .as_str()
        .unwrap()
        .contains("branches"));
}

#[test]
fn native_receiver_values_cover_class_interface_and_top_level_statements() {
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/symbols/receiver-values",
    );
    let check = |file: &str, symbol: &str, possible: bool| {
        let report = impact_val(&root, file, symbol);
        let callers = &report["productionCallers"];
        let mut expected = vec!["Shop/IWorker.cs", "Shop/Worker.cs"];
        if !matches!(symbol, "Instance" | "Same") {
            expected.insert(1, "Shop/Program.cs");
        }
        assert_eq!(caller_files(callers), expected, "{file} {symbol}");
        for caller in callers.as_array().unwrap() {
            assert_eq!(
                caller["possible"] == true,
                possible,
                "{file} {symbol} {caller}"
            );
        }
    };
    for name in [
        "DefaultValue",
        "Choose",
        "Copy",
        "Assign",
        "Check",
        "Uncheck",
    ] {
        check("Shop/Bowl.cs", name, false);
    }
    for name in [
        "Generic",
        "Pattern",
        "Awaited",
        "Compound",
        "Same",
        "Fluent",
        "Optional",
        "Index",
        "Property",
        "Operator",
        "Unary",
        "Array",
        "Tuple",
        "Anonymous",
        "Lambda",
        "Query",
        "Unknown",
        "Qualified",
        "Nullable",
        "CoalesceAssign",
        "Instance",
    ] {
        check("Shop/Bowl.cs", name, true);
    }
    for name in ["Conditional", "Fallback", "Local", "Typed", "Select"] {
        check("Shop/Bowl.cs", name, true);
        check("Shop/Cup.cs", name, true);
    }
    check("Shop/Cup.cs", "OtherResult", true);
    let other = impact_val(&root, "Shop/Bowl.cs", "OtherResult");
    assert!(caller_files(&other["productionCallers"]).is_empty());
}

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
