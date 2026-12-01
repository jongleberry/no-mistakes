use super::*;

#[test]
fn parent_discriminant_guards_require_resolved_row_triggers() {
    let catalog = load_fixture("discriminant-trigger-bindings.json").unwrap();
    let jobs = catalog.table("jobs").unwrap();
    assert_eq!(jobs.triggers.len(), 17);
    assert_eq!(
        catalog.discriminant_triggers(jobs).collect::<Vec<_>>(),
        [
            "bare_guard",
            "guard_with_explicit_attributes",
            "same_schema"
        ]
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

#[test]
fn qualified_discriminant_guards_require_catalog_schema_evidence() {
    let catalog = load_fixture("discriminant-trigger-no-schema.json").unwrap();
    let jobs = catalog.table("jobs").unwrap();
    assert_eq!(jobs.triggers.len(), 2);
    assert_eq!(
        catalog.discriminant_triggers(jobs).collect::<Vec<_>>(),
        ["bare"]
    );
}

#[test]
fn malformed_trigger_bindings_are_rejected_with_the_trigger_identity() {
    for fixture in [
        "discriminant-trigger-bad-relation.json",
        "discriminant-trigger-bad-function.json",
        "discriminant-trigger-truncated-identifier.json",
        "discriminant-trigger-truncated-argument.json",
        "discriminant-trigger-missing-arguments.json",
    ] {
        let error = load_fixture(fixture).unwrap_err();
        assert!(
            error.contains("table jobs trigger bad_guard has an unreadable definition"),
            "{fixture}: {error}"
        );
    }
}
