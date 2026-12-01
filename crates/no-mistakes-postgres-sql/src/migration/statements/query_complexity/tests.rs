use super::{collect, plan_scenario};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::tokenizer::Tokenizer;

#[test]
fn reads_only_valid_scenario_ids_on_the_preceding_line() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/statements/catalog-count-plan-scenarios.sql"
    ));
    let tokens = Tokenizer::new(&PostgreSqlDialect {}, source)
        .tokenize_with_location()
        .unwrap();
    let statements = crate::parse::parse_postgres_sql(source).unwrap();
    assert_eq!(plan_scenario(0, &tokens), None);
    assert_eq!(plan_scenario(2, &tokens), None);
    assert_eq!(plan_scenario(3, &tokens).as_deref(), Some("job-page_1"));
    for line in [1, 5, 7, 9] {
        assert_eq!(plan_scenario(line, &tokens), None);
    }
    let facts = collect(&statements, &[tokens.as_slice(); 6], None, &tokens);
    assert_eq!(facts.len(), 5);
}
