use std::collections::BTreeMap;

fn summary(cap: Option<u64>) -> BTreeMap<String, usize> {
    summary_of("schema.json", "sql/lookups.sql", cap)
}

fn summary_of(schema: &str, sql_path: &str, cap: Option<u64>) -> BTreeMap<String, usize> {
    super::domain_rows_summary("domain-rows-alias-shapes", schema, sql_path, cap)
}

#[test]
fn unset_reports_every_alias_shape() {
    assert_eq!(
        summary(None),
        BTreeMap::from([
            ("report seats".to_string(), 2),
            ("report shadows".to_string(), 1),
            ("report gaps".to_string(), 1),
            ("report others".to_string(), 1),
            ("report audit.bands".to_string(), 1),
            ("report audit.misses".to_string(), 1),
        ])
    );
}

#[test]
fn cap_5_accepts_partial_alias_gap_and_qualified_key() {
    assert_eq!(
        summary(Some(5)),
        BTreeMap::from([
            ("accept seats 5 5".to_string(), 1),
            ("report seats".to_string(), 1),
            ("report shadows".to_string(), 1),
            ("accept gaps 5 5".to_string(), 1),
            ("report others".to_string(), 1),
            ("accept audit.bands 5 5".to_string(), 1),
            ("report audit.misses".to_string(), 1),
        ])
    );
}

#[test]
fn cap_5_keeps_a_schema_qualifier_when_the_catalog_names_no_schema() {
    assert_eq!(
        summary_of("schema-unscoped.json", "sql/unscoped.sql", Some(5)),
        BTreeMap::from([("report plain".to_string(), 1)])
    );
}
