use super::build_import_table;
use crate::ast;
use std::path::PathBuf;

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/react-traits-analyze/import-table/fixture")
}

fn build_table_from_fixture(fixture_name: &str) -> super::ImportTable {
    let path = fixture_dir().join(fixture_name);
    let source = std::fs::read_to_string(&path).expect("fixture must be readable");
    ast::with_program(&path, &source, |program, _| build_import_table(program)).unwrap()
}

#[test]
fn default_import_resolved() {
    let table = build_table_from_fixture("default-import.tsx");
    let entry = table.get("Foo").expect("Foo should be in table");
    assert_eq!(entry.exported_name, "default");
    assert_eq!(entry.module, PathBuf::from("./Foo"));
}

#[test]
fn namespace_import_resolved() {
    let table = build_table_from_fixture("namespace-import.tsx");
    let entry = table.get("Foo").expect("Foo should be in table");
    assert_eq!(entry.exported_name, "*");
}

#[test]
fn named_import_resolved() {
    let table = build_table_from_fixture("named-import.tsx");
    let entry = table.get("Bar").expect("Bar should be in table");
    assert_eq!(entry.exported_name, "Bar");
}

#[test]
fn type_only_import_skipped() {
    let table = build_table_from_fixture("type-only-import.tsx");
    assert!(table.is_empty(), "type import should be skipped");
}

/// The table keeps what the file writes; the request resolves it, so a
/// missing file and an npm package are both entries.
#[test]
fn every_runtime_specifier_is_kept_as_written() {
    for fixture in ["unresolvable-import.tsx", "non-relative-import.tsx"] {
        assert!(!build_table_from_fixture(fixture).is_empty(), "{fixture}");
    }
}

#[test]
fn side_effect_import_skipped() {
    let table = build_table_from_fixture("side-effect-import.tsx");
    assert!(
        table.is_empty(),
        "side-effect import should produce no table entries"
    );
}

#[test]
fn a_type_specifier_in_a_runtime_import_is_left_out() {
    let table = build_table_from_fixture("type-specifier.tsx");
    assert!(table.get("Button").is_none());
    assert!(table.get("helper").is_some());
}
