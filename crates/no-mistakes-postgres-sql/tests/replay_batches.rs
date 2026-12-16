use no_mistakes_postgres_sql::{extract_migration_facts, extract_sql_statement_facts, SchemaState};

#[test]
fn shared_referrer() {
    let sql = include_str!("../../../test-cases/postgres/replay-batches/cascade.sql");
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("cascade.sql", &facts)]);
    let shared = state
        .opaque_statements
        .iter()
        .filter(|gap| {
            gap.target
                .as_ref()
                .is_some_and(|(schema, name)| schema == "public" && name == "shared")
        })
        .map(|gap| (gap.file.as_str(), gap.line, gap.reason.as_str()))
        .collect::<Vec<_>>();
    assert_eq!(
        shared,
        [(
            "cascade.sql",
            503,
            "foreign key may depend on an untracked dropped type"
        ); 2]
    );
    assert!(!state
        .relation("public", "shared")
        .unwrap()
        .coverage
        .all_proven());
    assert!(state
        .relation("public", "control")
        .unwrap()
        .coverage
        .all_proven());
}

#[test]
fn bare_renames() {
    let sql = include_str!("../../../test-cases/postgres/replay-batches/rename.sql");
    let facts = extract_sql_statement_facts(sql);
    assert_eq!(facts.selects.len(), 1);
}
