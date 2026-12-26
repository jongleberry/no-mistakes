#[test]
fn second_consumer_uses_predicates() {
    let rows = include!("cases/predicate_cases.rs");
    assert_eq!(rows.len(), 2);
}
