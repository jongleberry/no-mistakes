use super::{collect, embedded_plan_scenario, plan_scenario, scenario_id_from_block_comment};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::tokenizer::{Token, Tokenizer};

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

#[test]
fn block_comment_ids_accept_optional_delimiters_and_reject_extra_text() {
    assert_eq!(
        scenario_id_from_block_comment("plan-scenario: job-page_1").as_deref(),
        Some("job-page_1")
    );
    assert_eq!(
        scenario_id_from_block_comment("/* plan-scenario: job-page_1 */").as_deref(),
        Some("job-page_1")
    );
    assert_eq!(
        scenario_id_from_block_comment("/* plan-scenario: bad id */"),
        None
    );
    assert_eq!(
        scenario_id_from_block_comment("/* plan-scenario: id extra */"),
        None
    );
    assert_eq!(scenario_id_from_block_comment("/* note */"), None);
    assert_eq!(
        scenario_id_from_block_comment("/* plan-scenario: example"),
        None
    );
}

#[test]
fn embedded_marker_is_the_leading_block_comment_only() {
    let marked = "/* plan-scenario: example */ SELECT DISTINCT id FROM items";
    let tokens = tokenize(marked);
    let start = tokens
        .iter()
        .find(|token| matches!(token.token, Token::Word(_)))
        .unwrap()
        .span
        .start;
    assert_eq!(
        embedded_plan_scenario(&tokens, start).as_deref(),
        Some("example")
    );

    let interior = "SELECT DISTINCT /* plan-scenario: example */ id FROM items";
    let tokens = tokenize(interior);
    let start = tokens[0].span.start;
    assert_eq!(embedded_plan_scenario(&tokens, start), None);

    let line = "-- plan-scenario: example\nSELECT DISTINCT id FROM items";
    let tokens = tokenize(line);
    let start = tokens
        .iter()
        .find(|token| matches!(token.token, Token::Word(_)))
        .unwrap()
        .span
        .start;
    assert_eq!(embedded_plan_scenario(&tokens, start), None);
    assert_eq!(plan_scenario(2, &tokens).as_deref(), Some("example"));
    assert_eq!(
        embedded_plan_scenario(&[], sqlparser::tokenizer::Location { line: 1, column: 1 },),
        None
    );
}

fn tokenize(sql: &str) -> Vec<sqlparser::tokenizer::TokenWithSpan> {
    Tokenizer::new(&PostgreSqlDialect {}, sql)
        .tokenize_with_location()
        .unwrap()
}
