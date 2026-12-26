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

#[test]
fn scalar_subquery_domain_preserves_max_domain_rows_credit() {
    let dir = super::fixture_root().join("scalar-subquery-domain");
    let sql = std::fs::read_to_string(dir.join("queries.sql")).unwrap();
    let facts = extract_sql_statement_facts(&sql);
    assert!(!facts.parse_failed);
    assert_eq!(facts.bounds.len(), 4);
    let catalog = super::load_catalog(&dir.join("schema.json"));
    let mut views = super::ViewBounds::default();
    views.domain_rows = Some(5);
    type DomainCase<'a> = (&'a [&'a str], &'a [(&'a str, u64)], Option<u64>);
    let expected: [DomainCase<'_>; 4] = [
        (&["external_events"], &[("feature_flags", 2)], None),
        (&["external_events", "wide_buckets"], &[], Some(10)),
        (&[], &[], None),
        (&["external_events", "feature_flags"], &[], None),
    ];
    for (index, (fact, (want_off, want_acc, want_over))) in
        facts.bounds.iter().zip(expected).enumerate()
    {
        let judged = super::evaluate::judgment_with_views(fact, &catalog, &views);
        let tables: Vec<_> = judged.offenders.iter().map(|o| o.table.as_str()).collect();
        assert_eq!(tables, want_off, "statement {}", index + 1);
        let over = judged.offenders.iter().find_map(|o| o.domain_over);
        assert_eq!(over, want_over, "statement {}", index + 1);
        let accepts: Vec<_> = judged
            .accepts
            .iter()
            .map(|a| (a.table.as_str(), a.product))
            .collect();
        assert_eq!(accepts, want_acc, "statement {}", index + 1);
    }
}

#[test]
fn scalar_subquery_bare_reads_must_be_proven_local() {
    let dir = super::fixture_root().join("scalar-subquery-bare-read");
    let sql = std::fs::read_to_string(dir.join("queries.sql")).unwrap();
    let facts = extract_sql_statement_facts(&sql);
    assert!(!facts.parse_failed);
    assert_eq!(facts.bounds.len(), 5);
    let catalog = super::load_catalog(&dir.join("schema.json"));
    let expected: [&[&str]; 5] = [&["channels"], &["channels"], &[], &["channel_view"], &[]];
    for (index, (fact, want)) in facts.bounds.iter().zip(expected).enumerate() {
        let offenders: Vec<_> = super::offenders(fact, &catalog)
            .into_iter()
            .map(|offender| offender.table)
            .collect();
        assert_eq!(offenders, want, "statement {}", index + 1);
    }
}
