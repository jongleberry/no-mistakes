use super::contracts::collect;
use super::{language_dead_rows, DeadExportRows};
use std::path::Path;

fn report(file: &str) -> DeadExportRows {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/retained-exports/native-uses");
    language_dead_rows(Path::new(file), &[], Some(&root), None)
        .unwrap()
        .expect("native dead export rows")
}

fn check(rows: &DeadExportRows, names: &[&str], reason: Option<&str>) {
    for name in names {
        let result = rows
            .rows
            .iter()
            .find(|row| row.name == *name)
            .unwrap_or_else(|| panic!("missing {name} in {}", rows.file));
        assert_eq!(result.reason, reason, "{name}");
        assert_eq!(result.uncertain, reason.is_some(), "{name}");
        assert!(!result.referenced, "{name}");
        assert_eq!(result.importer_count, 0, "{name}");
    }
}

#[test]
fn csharp_overrides_and_partial_interface_implementations_keep_zero_importers() {
    let beacon = report("Harbor.cs");
    check(&beacon, &["ToString"], Some("csharp-override"));
    check(&beacon, &["Signal", "Buoy"], Some("same-file"));
    check(&beacon, &["Spare"], None);

    let sensor = report("Sensor.cs");
    check(
        &sensor,
        &["Align", "Index", "ClearDial", "Sample"],
        Some("csharp-interface"),
    );
    check(&sensor, &["CompareTo"], Some("unresolved-base"));
    check(&sensor, &["Untouched", "AlignOther"], None);
    check(&report("Plain.cs"), &["Align", "Index"], None);
}

#[test]
fn swift_coding_conformances_follow_extensions_in_the_target() {
    let tide = report("Sources/Harbor/Tide.swift");
    check(&tide, &["Tide", "doubled"], Some("same-file"));
    check(&tide, &["depth", "phase"], Some("swift-codable"));
    check(&tide, &["spare", "preview"], None);
    check(
        &report("Sources/Harbor/Rules.swift"),
        &["stamp"],
        Some("swift-codable"),
    );
    check(
        &report("Sources/Harbor/Meter.swift"),
        &["reading"],
        Some("swift-codable"),
    );
}

#[test]
fn swift_overrides_and_protocol_requirements_stay_with_their_owner() {
    let meter = report("Sources/Harbor/Meter.swift");
    check(&meter, &["restart", "scale"], Some("swift-override"));
    check(
        &meter,
        &["calibrate", "level", "resetDial", "displayDial"],
        Some("swift-protocol"),
    );
    check(&meter, &["description"], Some("unresolved-base"));
    check(&meter, &["untouched"], None);

    let auxiliary = report("Sources/Harbor/Auxiliary.swift");
    check(&auxiliary, &["calibrate", "level"], Some("swift-protocol"));
    check(&auxiliary, &["debugDescription"], Some("unresolved-base"));
    check(&auxiliary, &["calibrateAuxiliary"], None);
    check(
        &report("Sources/Harbor/Plain.swift"),
        &["stamp", "calibrate", "unusedFactory"],
        None,
    );
}

#[test]
fn sendable_and_unrelated_names_supply_no_contract_hints() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/retained-exports/native-uses");
    for file in ["Plain.cs", "Sources/Harbor/Plain.swift"] {
        let view = super::load::prepare_file(Path::new(file), Some(&root), None)
            .unwrap()
            .unwrap();
        assert!(collect(&view).is_empty(), "{file}");
    }
}
