use super::offenders;
use super::{fixture_root, load_catalog};
use no_mistakes_postgres_engine::extract_sql_statement_facts;

#[test]
fn recursive_depth_requires_increasing_capped_steps_bounded_seed_and_key_join() {
    let sql = std::fs::read_to_string(fixture_root().join("column-policy/sql/recursive-depth.sql"))
        .unwrap();
    let facts = extract_sql_statement_facts(&sql);
    assert!(!facts.parse_failed);
    assert_eq!(facts.bounds.len(), 14);
    let catalog = load_catalog(&fixture_root().join("schema.json"));
    let counts: Vec<_> = facts
        .bounds
        .iter()
        .map(|fact| offenders(fact, &catalog).len())
        .collect();
    assert_eq!(counts, [0, 0, 1, 1, 1, 1, 1, 1, 1, 0, 0, 1, 1, 1]);
}

#[test]
fn recursive_projection_shapes_keep_unsupported_anchors_conservative() {
    let sql = std::fs::read_to_string(
        fixture_root().join("column-policy/sql/recursive-depth-shapes.sql"),
    )
    .unwrap();
    let facts = extract_sql_statement_facts(&sql);
    assert!(!facts.parse_failed);
    let catalog = load_catalog(&fixture_root().join("schema.json"));
    let counts: Vec<_> = facts
        .bounds
        .iter()
        .map(|fact| offenders(fact, &catalog).len())
        .collect();
    assert_eq!(counts, [1, 0, 1, 0]);
}
