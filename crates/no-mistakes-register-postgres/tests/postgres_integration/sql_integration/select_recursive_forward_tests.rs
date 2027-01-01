fn fixture() -> std::path::PathBuf {
    no_mistakes_core::test_support::rule_fixture_root("postgres-explicit-columns")
        .join("recursive-forward")
}

#[test]
fn recursive_forward_aliases_are_local_in_select_and_dependency_facts() {
    let sql = std::fs::read_to_string(fixture().join("sql/forward.sql")).unwrap();
    let facts = no_mistakes_register_postgres::postgres::extract_sql_statement_facts(&sql);
    assert!(!facts.parse_failed);
    assert_eq!(
        facts
            .bounds
            .iter()
            .filter(|fact| fact.statement_start == Some((fact.line, fact.column)))
            .count(),
        7
    );
    let scalar_reads: Vec<_> = facts
        .bounds
        .iter()
        .filter(|fact| fact.statement_start != Some((fact.line, fact.column)))
        .collect();
    assert_eq!(scalar_reads.len(), 1);
    let scalar = scalar_reads[0];
    assert_eq!(scalar.line, 8);
    assert!(scalar.body.is_none());
    assert_eq!(scalar.query.items[0].alias.as_deref(), Some("later_cte"));
    assert!(matches!(
        &scalar.query.items[0].kind,
        no_mistakes_register_postgres::postgres::SqlBoundItemKind::Query(_)
    ));
    assert_eq!(
        facts
            .selects
            .iter()
            .flat_map(|select| select.tables.iter())
            .map(String::as_str)
            .collect::<Vec<_>>(),
        [
            "accounts",
            "accounts",
            "accounts",
            "accounts",
            "later_cte",
            "accounts",
            "public.later_cte",
            "accounts",
            "accounts",
            "accounts",
            "accounts",
            "accounts"
        ]
    );
    assert_eq!(
        facts
            .selects
            .iter()
            .flat_map(|select| &select.star_projections)
            .map(|star| (star.relation.as_str(), star.line))
            .collect::<Vec<_>>(),
        [("later_cte", 4), ("public.later_cte", 5)]
    );
}
