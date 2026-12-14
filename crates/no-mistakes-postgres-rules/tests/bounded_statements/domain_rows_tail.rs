use std::collections::BTreeMap;

fn summary(cap: Option<u64>) -> BTreeMap<String, usize> {
    super::domain_rows_summary("domain-rows-tail", "schema.json", "sql/lookups.sql", cap)
}

#[test]
fn unset_reports_the_consent_scan() {
    // GROUP BY batch.id, with batch.id = $1, already bounds the joined rows.
    assert_eq!(
        summary(None),
        BTreeMap::from([("report tail_consents".to_string(), 1)])
    );
}

#[test]
fn cap_5000_accepts_the_enum_suffix() {
    assert_eq!(
        summary(Some(5000)),
        BTreeMap::from([("accept tail_consents 3 5000".to_string(), 1)])
    );
}
