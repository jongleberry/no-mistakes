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
