use super::*;

#[test]
fn physical_sites_share_targets_but_native_offsets_are_distinct() {
    let sql = include_str!(
        "../../../../test-cases/rules/postgres-no-offset/fixture/review-followups/db/locations.sql"
    );
    let statement = no_mistakes_postgres_engine::extract_sql_statement_facts(sql);
    assert!(violates(&statement));
    let mut ordinals = Ordinals::default();
    let targets = sites(&statement)
        .map(|(_, fact)| {
            let ordinal = ordinals.occurrence(Some(fact.line));
            assert_eq!(ordinals.occurrence(Some(fact.line)), ordinal);
            let item = finding("db/locations.sql", &fact, ordinal);
            (item.line, item.target.unwrap())
        })
        .collect::<Vec<_>>();
    assert_eq!(
        targets,
        [(4, "offset".to_owned()), (9, "offset#2".to_owned())]
    );
    assert_eq!(ordinals.occurrence(None), 3);
    assert_eq!(ordinals.occurrence(None), 4);
}
