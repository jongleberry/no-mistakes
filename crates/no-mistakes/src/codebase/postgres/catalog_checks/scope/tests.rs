use super::RuleInput;

fn input(yaml: &str) -> RuleInput {
    serde_yaml::from_str(yaml).unwrap()
}

#[test]
fn idempotent_insert_replays_only_without_a_saved_catalog() {
    let rule = "postgres-idempotent-insert";
    assert!(input("{}").uses_catalog(rule, false, true));
    assert!(!input("{}").uses_catalog(rule, false, false));
    assert!(!input("schemaCatalogPath: schema.json").uses_catalog(rule, false, true));
}

#[test]
fn keyed_lookups_need_no_catalog_when_views_are_listed() {
    let rule = "postgres-no-duplicate-keyed-lookups";
    assert!(input("views: {}").uses_catalog(rule, false, false));
    assert!(input("views: {plain: [], materialized: []}").uses_catalog(rule, false, false));
    assert!(!input("views: {plain: [totals]}").uses_catalog(rule, false, false));
    assert!(!input("views: {materialized: [totals]}").uses_catalog(rule, false, false));
    assert!(input("views: {plain: [totals]}").uses_catalog(rule, true, false));
}
