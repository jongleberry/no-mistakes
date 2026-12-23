use super::classify_sql_access;
use serde_json::Value;

#[test]
fn every_saved_statement_has_its_expected_access() {
    let path = crate::test_support::fixture_root("postgres-access").join("cases.json");
    let cases: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let wrong: Vec<_> = cases
        .iter()
        .filter_map(|case| {
            let sql = case["sql"].as_str().unwrap();
            let may_continue = case["mayContinue"].as_bool().unwrap();
            let actual = serde_json::to_value(classify_sql_access(sql, may_continue)).unwrap();
            (actual != case["access"]).then(|| format!("{sql:?} {may_continue}: {actual}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}
