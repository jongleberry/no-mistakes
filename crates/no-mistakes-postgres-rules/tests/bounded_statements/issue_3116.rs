use super::offenders;
use no_mistakes_postgres_engine::extract_sql_statement_facts;

#[test]
fn issue_3116_recursive_and_correlated_key_lookups_keep_unsafe_controls() {
    let root = super::fixture_root().join("../issue-3116/fixture");
    let catalog = super::load_catalog(&root.join("schema.json"));
    for (name, expected) in [
        ("recursive.sql", vec![0, 1, 1, 1, 1, 1]),
        ("correlated.sql", vec![0, 1, 0, 1, 1, 1, 1, 0, 1]),
        ("lateral-bare.sql", vec![2, 0]),
        ("correlated-unknown.sql", vec![0, 1, 1, 1]),
    ] {
        let sql = std::fs::read_to_string(root.join(name)).unwrap();
        let facts = extract_sql_statement_facts(&sql);
        assert!(!facts.parse_failed, "{name}");
        let counts: Vec<_> = facts
            .bounds
            .iter()
            .map(|fact| offenders(fact, &catalog).len())
            .collect();
        assert_eq!(counts, expected, "{name}");
    }
}
