fn fixture() -> std::path::PathBuf {
    no_mistakes_core::test_support::rule_fixture_root("postgres-explicit-columns")
        .join("mutation-table")
}

#[test]
fn mutation_table_arms_preserve_identity_locations_and_exists_star_policy() {
    let sql = std::fs::read_to_string(fixture().join("sql/mutations.sql")).unwrap();
    let facts = no_mistakes_register_postgres::postgres::extract_sql_statement_facts(&sql);
    assert!(!facts.parse_failed);
    let arms: Vec<_> = facts
        .selects
        .iter()
        .filter(|select| {
            select
                .tables
                .iter()
                .any(|table| table.starts_with("public."))
        })
        .collect();
    assert_eq!(
        arms.iter()
            .map(|fact| (
                fact.tables[0].as_str(),
                fact.line,
                fact.star_projections.len()
            ))
            .collect::<Vec<_>>(),
        [
            ("public.topics", 2, 0),
            ("public.\"Topics\"", 3, 0),
            ("public.topics", 4, 1),
            ("public.topics", 5, 1),
            ("public.topics", 6, 1),
            ("public.topics", 7, 1),
            ("public.topics", 11, 0)
        ]
    );
    assert!(facts
        .selects
        .iter()
        .all(|select| !select.tables.iter().any(|table| table == "topics")));
    assert_eq!(facts.updates.len(), 4);
    assert_eq!(facts.deletes.len(), 4);
    assert_eq!(
        facts
            .bounds
            .iter()
            .filter(|fact| fact.target.is_some())
            .count(),
        8
    );
    let scalar_reads: Vec<_> = facts
        .bounds
        .iter()
        .filter(|fact| fact.target.is_none())
        .collect();
    assert_eq!(
        scalar_reads
            .iter()
            .map(|fact| fact.line)
            .collect::<Vec<_>>(),
        [4, 5]
    );
    use no_mistakes_register_postgres::postgres::SqlBoundItemKind;
    for scalar in scalar_reads {
        assert!(scalar.body.is_none());
        let SqlBoundItemKind::Query(right) = &scalar.query.items[1].kind else {
            panic!("scalar UNION must retain its TABLE arm");
        };
        assert!(
            matches!(&right.items[0].kind, SqlBoundItemKind::Table(name) if name == "public.topics")
        );
    }
    assert!(facts.limit_uses.is_empty());
}
