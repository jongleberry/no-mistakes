#[test]
fn reads_dynamic_fixture() {
    let rows = include!("cases/predicate_cases.rs");
    for (label, cfg) in rows {
        let contents = std::fs::read_to_string(cfg).unwrap();
        assert!(!label.is_empty() && !contents.is_empty());
    }
}
