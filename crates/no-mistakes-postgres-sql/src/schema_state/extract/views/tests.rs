use super::{bind_natural_join, BTreeSet, Statement};

#[test]
fn frozen_join_keys_only_apply_to_one_natural_join() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/frozen-join-shapes.sql"
    ));
    let keys = BTreeSet::from(["id".to_owned()]);
    let mut bound = Vec::new();
    for statement in crate::parse_postgres_sql(sql).unwrap() {
        let Statement::Query(mut query) = statement else {
            panic!("expected a query");
        };
        let original = query.clone();
        if bind_natural_join(&mut query, &keys).is_some() {
            bound.push(query);
        } else {
            assert_eq!(query, original);
        }
    }
    let [query] = bound.as_slice() else {
        panic!("only the natural join should accept the frozen keys");
    };
    let usage = crate::usage::SqlCatalogUsage::collect_query(query);
    assert_eq!(usage.columns, keys);
    assert!(usage.wildcard_relations.is_empty());
}
