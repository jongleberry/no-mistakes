use no_mistakes_postgres_engine::extract_sql_statement_facts;

#[test]
fn scalar_subquery_key_lookups_depend_on_their_outer_rows() {
    let dir = super::fixture_root().join("scalar-subquery-key");
    let sql = std::fs::read_to_string(dir.join("queries.sql")).unwrap();
    let facts = extract_sql_statement_facts(&sql);
    assert!(!facts.parse_failed);
    assert_eq!(facts.bounds.len(), 18);
    let catalog = super::load_catalog(&dir.join("schema.json"));
    let expected: [&[&str]; 18] = [
        &[],
        &["entry_channels", "channels", "channels", "categories"],
        &[],
        &["channels"],
        &["channels"],
        &[],
        &["channels"],
        &[],
        &["channel_slots"],
        &["entries", "channels", "categories"],
        &["channels"],
        &[],
        &[],
        &["categories", "channels"],
        &[],
        &["channels"],
        &["entries", "channel_view"],
        &[],
    ];
    for (index, (fact, want)) in facts.bounds.iter().zip(expected).enumerate() {
        let offenders: Vec<_> = super::offenders(fact, &catalog)
            .into_iter()
            .map(|offender| offender.table)
            .collect();
        assert_eq!(offenders, want, "statement {}", index + 1);
    }
}
