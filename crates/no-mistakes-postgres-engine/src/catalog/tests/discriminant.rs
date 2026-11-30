use super::*;

#[test]
fn parent_discriminant_guards_require_resolved_row_triggers() {
    let catalog = load_fixture("discriminant-trigger-bindings.json").unwrap();
    let jobs = catalog.table("jobs").unwrap();
    assert_eq!(jobs.triggers.len(), 8);
    assert_eq!(
        catalog.discriminant_triggers(jobs).collect::<Vec<_>>(),
        ["same_schema"]
    );
}

#[test]
fn parent_discriminant_guards_accept_only_supported_body_shapes() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-table-shape/fixture/discriminant-triggers");
    let catalog = SchemaCatalog::load(&root, "schema.json", &FsSources).unwrap();
    let jobs = catalog.table("jobs").unwrap();
    let mut recognized = catalog.discriminant_triggers(jobs).collect::<Vec<_>>();
    recognized.sort_unstable();
    assert_eq!(
        recognized,
        [
            "bare_reversed_guard",
            "dollar_guard",
            "escaped_guard",
            "kept_guard",
            "raise_alias_guard",
            "typed_guard",
        ]
    );
}
