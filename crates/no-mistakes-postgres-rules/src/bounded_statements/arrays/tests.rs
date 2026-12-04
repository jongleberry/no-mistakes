use super::scalar_type;

#[test]
fn builtin_scalar_type_proofs_preserve_catalog_namespace_and_array_boundaries() {
    let root = super::super::test_support::fixture_root();
    let catalog = no_mistakes_postgres_engine::SchemaCatalog::from_json(
        &std::fs::read_to_string(root.join("schema.json")).unwrap(),
    )
    .unwrap();
    let cases: Vec<(String, bool)> = serde_json::from_str(
        &std::fs::read_to_string(root.join("finite-builtin-scalar-types.json")).unwrap(),
    )
    .unwrap();
    for (ty, expected) in cases {
        assert_eq!(scalar_type(&ty, &catalog), expected, "{ty}");
    }
}

#[test]
fn region_non_postgres_array_syntax_is_not_an_indexed_scalar() {
    let root = super::super::test_support::fixture_root();
    let catalog = no_mistakes_postgres_engine::SchemaCatalog::from_json(
        &std::fs::read_to_string(root.join("schema.json")).unwrap(),
    )
    .unwrap();
    for raw in ["ARRAY", "ARRAY<integer>", "Array(Int)"] {
        assert!(!super::indexed_type(raw, &catalog), "{raw}");
    }
}

#[test]
fn builtin_scalar_inventory_matches_the_saved_postgres_types() {
    let expected = include_str!("../../../../../test-cases/rules/postgres-bounded-statements/fixture/catalog/finite-builtin-scalar-types.txt");
    assert!(super::BUILTIN_SCALARS.iter().copied().eq(expected.lines()));
}
