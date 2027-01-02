use super::{language_dead_rows, DeadExportRow, DeadExportRows};
use std::path::Path;

fn report(file: &str) -> DeadExportRows {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/retained-exports/native-receiver-uses");
    language_dead_rows(Path::new(file), &[], Some(&root), None)
        .unwrap()
        .expect("native dead export rows")
}

fn row<'a>(rows: &'a DeadExportRows, name: &str) -> &'a DeadExportRow {
    rows.rows
        .iter()
        .find(|row| row.name == name)
        .unwrap_or_else(|| panic!("missing {name} in {}", rows.file))
}

fn assert_proven(rows: &DeadExportRows, names: &[&str], count: usize) {
    for name in names {
        let r = row(rows, name);
        assert!(r.referenced, "{}: {name} not referenced", rows.file);
        assert_eq!(r.importer_count, count, "{}: {name}", rows.file);
        assert!(!r.uncertain, "{}: {name} uncertain", rows.file);
        assert_eq!(r.reason, None, "{}: {name} reason", rows.file);
    }
}

fn assert_dead(rows: &DeadExportRows, names: &[&str]) {
    for name in names {
        let r = row(rows, name);
        assert!(!r.referenced, "{}: {name} referenced", rows.file);
        assert_eq!(r.importer_count, 0, "{}: {name}", rows.file);
        assert!(!r.uncertain, "{}: {name} uncertain", rows.file);
        assert_eq!(r.reason, None, "{}: {name} reason", rows.file);
    }
}

fn assert_uncertain(rows: &DeadExportRows, names: &[&str], reason: Option<&str>) {
    for name in names {
        let r = row(rows, name);
        assert!(!r.referenced, "{}: {name} referenced", rows.file);
        assert_eq!(r.importer_count, 0, "{}: {name}", rows.file);
        assert!(r.uncertain, "{}: {name} not uncertain", rows.file);
        assert_eq!(r.reason, reason, "{}: {name} reason", rows.file);
    }
}

#[test]
fn swift_implicit_self_extension_reads_prove_valid_uses_and_exclude_near_misses() {
    let lantern = report("SwiftPkg/Sources/Core/Lantern.swift");
    assert_proven(&lantern, &["brightness", "color", "focus"], 1);
    assert_dead(
        &lantern,
        &[
            "shadowedLocal",
            "shadowedParam",
            "internalCrossModule",
            "unimportedModule",
            "outerOnly",
            "nestedOnly",
            "spare",
        ],
    );

    assert_dead(
        &report("SwiftPkg/Sources/Core/Unrelated.swift"),
        &["brightness"],
    );
    assert_dead(
        &report("SwiftPkg/Sources/Core/PrivateOverlap.swift"),
        &["privateOnly"],
    );
    assert_dead(
        &report("SwiftPkg/Sources/Core/LocalLantern.swift"),
        &["glow"],
    );
    assert_uncertain(
        &report("SwiftPkg/Sources/Core/DupA.swift"),
        &["reading"],
        None,
    );
}

#[test]
fn csharp_partial_fields_prove_unambiguous_calls_and_preserve_boundaries() {
    let service = report("Main/Service.cs");
    assert_proven(&service, &["Dispatch", "Flush"], 1);
    assert_uncertain(
        &service,
        &["ConditionalCall", "UnresolvedField", "Unused"],
        Some("unresolved-base"),
    );

    let plain = report("Main/PlainService.cs");
    assert_dead(
        &plain,
        &[
            "LocalShadow",
            "ParamShadow",
            "WrongNamespacePart",
            "WrongProjectPart",
            "PrivateNested",
        ],
    );

    let unrelated = report("Main/UnrelatedTarget.cs");
    assert_dead(&unrelated, &["Dispatch"]);
    assert_proven(&unrelated, &["LocalShadow", "ParamShadow"], 1);

    assert_dead(&report("Main/Outer.cs"), &["Ping"]);
    assert_proven(&report("Main/Outer.Inner.cs"), &["Ping"], 1);
    assert_uncertain(&report("Main/AmbiguousOne.cs"), &["Run"], None);
    assert_uncertain(&report("Main/AmbiguousTwo.cs"), &["Run"], None);
}

#[test]
fn csharp_qualified_alias_nested_generic_and_visibility_boundaries() {
    let target = report("Main/CoverageTarget.cs");
    assert_proven(
        &target,
        &["GlobalCall", "AliasCall", "InternalCall", "Tag", "Ping"],
        1,
    );
    assert_proven(&report("Main/SecretPart.Decl.cs"), &["SecretCall"], 1);
}
