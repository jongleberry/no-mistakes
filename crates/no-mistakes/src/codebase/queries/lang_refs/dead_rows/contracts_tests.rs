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
fn swift_typealias_targets_are_same_file_uses() {
    let aliases = report("Sources/Harbor/Aliases.swift");
    check(
        &aliases,
        &["Original", "Envelope", "Payload"],
        Some("same-file"),
    );
    check(&aliases, &["Alias", "Message"], None);
}

#[test]
fn swift_overrides_and_protocol_requirements_stay_with_their_owner() {
    let meter = report("Sources/Harbor/Meter.swift");
    check(&meter, &["restart", "scale"], Some("swift-override"));
    check(
        &meter,
        &["calibrate", "level", "resetDial"],
        Some("swift-protocol"),
    );
    check(&meter, &["description"], Some("unresolved-base"));
    check(&meter, &["untouched", "displayDial"], None);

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

#[test]
fn csharp_native_reads_exclude_documentation() {
    let rows = report("Reads.cs");
    check(
        &rows,
        &[
            "Reset",
            "Next",
            "Chain",
            "Indexed",
            "Named",
            "Callback",
            "Ring",
            "Parcel",
            "MarkAttribute",
        ],
        Some("same-file"),
    );
    check(&rows, &["Idle", "Run"], None);
}

#[test]
fn csharp_contracts_respect_imports() {
    check(
        &report("External.cs"),
        &["Required"],
        Some("unresolved-base"),
    );
    let rows = report("Imported.cs");
    check(&rows, &["Index", "Align"], Some("csharp-interface"));
    check(&rows, &["Uncalled"], None);
}

#[test]
fn swift_native_reads_include_key_paths_and_selectors() {
    let rows = report("Sources/Harbor/Reads.swift");
    check(
        &rows,
        &["press", "tapped", "name", "caption", "capturedValue"],
        Some("same-file"),
    );
    check(&rows, &["spareKey", "aliasOnly", "labelOnly"], None);
}

#[test]
fn swift_unowned_files_use_local_contracts() {
    let rows = report("Loose.swift");
    check(&rows, &["first", "second"], Some("swift-codable"));
    check(&rows, &["needed"], Some("swift-protocol"));
    check(&rows, &["uncertain"], Some("unresolved-base"));
    check(&rows, &["spareLoose"], None);
    let shadow = report("Shadow.swift");
    check(&shadow, &["encodeLocal"], Some("swift-protocol"));
    check(&shadow, &["ignored"], None);
}

#[test]
fn csharp_short_attribute_names_keep_both_candidates() {
    let rows = report("Attributes.cs");
    check(
        &rows,
        &[
            "AssemblyHintAttribute",
            "ModuleHintAttribute",
            "TypeHintAttribute",
            "Tag",
            "TagAttribute",
            "InputHintAttribute",
            "ResultHintAttribute",
            "QualifiedHintAttribute",
            "GenericHintAttribute",
            "FirstHintAttribute",
            "LastHintAttribute",
        ],
        Some("same-file"),
    );
    check(
        &rows,
        &[
            "UnusedAttribute",
            "AppAttribute",
            "ArgumentOnlyAttribute",
            "A1",
        ],
        None,
    );
}
