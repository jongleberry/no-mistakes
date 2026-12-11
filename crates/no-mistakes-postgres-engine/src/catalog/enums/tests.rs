use super::{names, SchemaCatalog};
use crate::catalog::enums::EnumIndex;

#[test]
fn enum_lookups_decode_catalog_keys_once() {
    let path = crate::test_support::rule_fixture_root("postgres-key-column-types")
        .join("selected-schema-enum/schema.json");
    let catalog = SchemaCatalog::from_json(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(catalog.enum_type("app.priority").unwrap().values, ["local"]);
    let index: &EnumIndex = catalog.projections().enum_index.get().unwrap();
    assert_eq!(index.exact.len(), catalog.enums().count());
    let indexed = names::key_work::count();
    for _ in 0..100 {
        assert!(catalog.enum_type("app.priority").is_some());
        assert_eq!(catalog.enum_type("priority").unwrap().values, ["local"]);
        assert_eq!(
            catalog.enum_type("shared.priority").unwrap().values,
            ["foreign"]
        );
        assert!(catalog.enum_type("audit.priority").is_none());
    }
    assert_eq!(names::key_work::count(), indexed);
}

#[test]
fn enum_lookup_preserves_ambiguity_when_qualifying_bare_catalog_keys() {
    let fixture =
        include_str!("../../../../../fixtures/postgres/catalog/enum-identity-duplicates.json");
    let catalog = SchemaCatalog::from_json(fixture).unwrap();
    assert!(catalog.enum_type("account_state").is_some());
    assert!(catalog.enum_type("public.account_state").is_none());
    assert!(catalog.enum_type("public.usage_state").is_some());
}
