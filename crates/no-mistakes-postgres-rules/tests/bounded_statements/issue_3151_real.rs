use super::offenders;
use no_mistakes_postgres_engine::extract_sql_statement_facts;

#[test]
fn catalog_function_body_and_saved_union_sql_have_the_same_bounded_inputs() {
    let root = super::fixture_root().join("../issue-3151-real/fixture");
    let catalog = super::load_catalog(&root.join("schema.json"));
    let raw = std::fs::read_to_string(root.join("raw-catalog.sql")).unwrap();
    let function = catalog
        .functions()
        .find(|function| function.key == "public.notice_target_states(integer, integer[])")
        .expect("saved catalog function");
    assert_eq!(function.returns_set, Some(true));
    let body = function.body.as_deref().expect("parsed SQL function body");
    assert_eq!(body.trim(), raw.trim());
    for (name, sql) in [("raw SQL", raw.as_str()), ("catalog function body", body)] {
        let facts = extract_sql_statement_facts(sql);
        assert!(!facts.parse_failed, "{name}");
        assert!(!facts.bounds.is_empty(), "{name}: missing query facts");
        for fact in &facts.bounds {
            assert!(
                offenders(fact, &catalog).is_empty(),
                "{name}: unexpected unbounded input"
            );
        }
    }
}

#[test]
fn lateral_projection_does_not_bound_an_independent_cte_driver() {
    let root = super::fixture_root().join("../issue-3151-real/fixture");
    let catalog = super::load_catalog(&root.join("schema.json"));
    let sql = std::fs::read_to_string(root.join("cte-driver.sql")).unwrap();
    let facts = extract_sql_statement_facts(&sql);
    assert!(!facts.parse_failed);
    assert!(!facts.bounds.is_empty());
    assert!(facts.bounds.iter().any(|fact| {
        offenders(fact, &catalog)
            .iter()
            .any(|offender| catalog.same_relation(&offender.table, "notice_targets"))
    }));
}
