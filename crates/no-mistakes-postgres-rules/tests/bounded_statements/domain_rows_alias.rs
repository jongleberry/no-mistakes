use std::collections::BTreeMap;

fn summary(cap: Option<u64>) -> BTreeMap<String, usize> {
    super::domain_rows_summary("domain-rows-alias", "schema.json", "sql/lookups.sql", cap)
}

#[test]
fn unset_reports_each_alias_lookup() {
    assert_eq!(
        summary(None),
        BTreeMap::from([("report alias_slots".to_string(), 3)])
    );
}

#[test]
fn cap_5_accepts_the_visible_range_and_the_physical_range() {
    assert_eq!(
        summary(Some(5)),
        BTreeMap::from([
            ("accept alias_slots 5 5".to_string(), 2),
            ("report alias_slots".to_string(), 1),
        ])
    );
}
