use no_mistakes_postgres_engine::extract_sql_statement_facts;

fn sql(name: &str) -> String {
    std::fs::read_to_string(super::fixture_root().join("sql").join(name)).unwrap()
}

#[test]
fn bounded_subqueries_compared_with_derived_columns_stay_quiet() {
    let sql = sql("derived-pin-quiet.sql");
    let facts = extract_sql_statement_facts(&sql);
    assert!(!facts.parse_failed);
    assert_eq!(facts.bounds.len(), 9);
    let catalog = super::catalog();
    for (index, fact) in facts.bounds.iter().enumerate() {
        assert_eq!(
            super::offenders(fact, &catalog).len(),
            0,
            "statement {index}"
        );
    }
}

#[test]
fn ordinary_single_value_groups_stay_quiet() {
    let sql = sql("derived-group-quiet.sql");
    let facts = extract_sql_statement_facts(&sql);
    assert!(!facts.parse_failed);
    assert_eq!(facts.bounds.len(), 2);
    let catalog = super::catalog();
    for (index, fact) in facts.bounds.iter().enumerate() {
        assert_eq!(
            super::offenders(fact, &catalog).len(),
            0,
            "statement {index}"
        );
    }
}

#[test]
fn a_group_follows_an_unnamed_derived_column_to_its_single_value() {
    let sql = sql("derived-group-follow.sql");
    let facts = extract_sql_statement_facts(&sql);
    assert!(!facts.parse_failed);
    assert_eq!(facts.bounds.len(), 3);
    let catalog = super::catalog();
    for (index, fact) in facts.bounds.iter().enumerate() {
        assert_eq!(
            super::offenders(fact, &catalog).len(),
            0,
            "statement {index}"
        );
    }
}

#[test]
fn a_group_does_not_invent_a_single_value_for_negative_shapes() {
    let sql = sql("derived-group-negative.sql");
    let facts = extract_sql_statement_facts(&sql);
    assert!(!facts.parse_failed);
    assert_eq!(facts.bounds.len(), 3);
    let catalog = super::catalog();
    for (index, fact) in facts.bounds.iter().enumerate() {
        let offenders = super::offenders(fact, &catalog);
        assert_eq!(offenders.len(), 1, "statement {index}: {offenders:?}");
        assert_eq!(offenders[0].table, "orders", "statement {index}");
    }
}

#[test]
fn an_unbounded_subquery_compared_with_a_computed_derived_column_is_judged() {
    let sql = sql("derived-pin-computed.sql");
    let facts = extract_sql_statement_facts(&sql);
    assert!(!facts.parse_failed);
    assert_eq!(facts.bounds.len(), 5);
    let catalog = super::catalog();
    for (index, fact) in facts.bounds.iter().enumerate() {
        let offenders = super::offenders(fact, &catalog);
        assert_eq!(offenders.len(), 1, "statement {index}: {offenders:?}");
        assert_eq!(offenders[0].table, "orders", "statement {index}");
    }
}

#[test]
fn a_scalar_cast_follows_an_unnamed_derived_column() {
    let sql = sql("derived-scalar-cast.sql");
    let facts = extract_sql_statement_facts(&sql);
    assert!(!facts.parse_failed);
    assert_eq!(facts.bounds.len(), 4);
    let catalog = super::catalog();
    for (index, fact) in facts.bounds.iter().enumerate() {
        let offenders = super::offenders(fact, &catalog);
        assert_eq!(offenders.len(), 0, "statement {index}: {offenders:?}");
    }
}

#[test]
fn a_scalar_cast_does_not_trust_ambiguous_or_unbounded_derived_columns() {
    let sql = sql("derived-scalar-cast-negative.sql");
    let facts = extract_sql_statement_facts(&sql);
    assert!(!facts.parse_failed);
    assert_eq!(facts.bounds.len(), 2);
    let catalog = super::catalog();
    let first = super::offenders(&facts.bounds[0], &catalog);
    let second = super::offenders(&facts.bounds[1], &catalog);
    assert_eq!(
        first.iter().map(|o| o.table.as_str()).collect::<Vec<_>>(),
        ["accounts"],
        "statement 0: {first:?}"
    );
    assert_eq!(
        second.iter().map(|o| o.table.as_str()).collect::<Vec<_>>(),
        ["orders", "accounts"],
        "statement 1: {second:?}"
    );
}

#[test]
fn correlated_any_subqueries_project_outer_key_reads() {
    let dir = super::fixture_root().join("derived-correlated-any");
    let sql = std::fs::read_to_string(dir.join("queries.sql")).unwrap();
    let facts = extract_sql_statement_facts(&sql);
    assert!(!facts.parse_failed);
    assert_eq!(facts.bounds.len(), 55);
    let catalog = super::load_catalog(&dir.join("schema.json"));
    let expected: [&[&str]; 55] = [
        &[],
        &[],
        &["orders"],
        &["orders"],
        &[],
        &[],
        &[],
        &[],
        &["order_view"],
        &[],
        &[],
        &["orders"],
        &[],
        &[],
        &[],
        &[],
        &[],
        &[],
        &["orders"],
        &["accounts"],
        &["orders"],
        &["orders"],
        &[],
        &[],
        &[],
        &[],
        &["order_view"],
        &["orders", "accounts"],
        &["orders"],
        &["orders"],
        &["orders"],
        &["orders", "accounts"],
        &["order_view"],
        &[],
        &[],
        &[],
        &[],
        &["orders"],
        &["orders"],
        &["order_view"],
        &["orders"],
        &[],
        &[],
        &[],
        &["orders"],
        &[],
        &["orders"],
        &["memberships"],
        &[],
        &["membership_view"],
        &[],
        &["orders"],
        &[],
        &["order_view"],
        &[],
    ];
    for (index, (fact, want)) in facts.bounds.iter().zip(expected).enumerate() {
        let offenders: Vec<_> = super::offenders(fact, &catalog)
            .into_iter()
            .map(|offender| offender.table)
            .collect();
        assert_eq!(offenders, want, "statement {index}");
    }
}
