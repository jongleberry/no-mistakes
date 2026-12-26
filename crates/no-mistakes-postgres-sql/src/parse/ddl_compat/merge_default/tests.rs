use super::rewrite;
use sqlparser::{
    dialect::PostgreSqlDialect,
    tokenizer::{Token, Tokenizer},
};

#[test]
fn merge_default_retains_action_and_source() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/sql-relations/merge-default/source.sql"
    ));
    let mut tokens = Tokenizer::new(&PostgreSqlDialect {}, sql)
        .tokenize_with_location()
        .unwrap();
    tokens.retain(|t| !matches!(t.token, Token::Whitespace(_)));
    let mut chunks = tokens.split(|t| t.token == Token::SemiColon);
    assert!(rewrite(chunks.next().unwrap()).is_some());
    assert!(rewrite(chunks.next().unwrap()).is_none());
    let statements = crate::parse::parse_postgres_sql(sql).expect("valid MERGE");
    assert_eq!(statements.len(), 2);
    assert!(statements[0].to_string().contains("VALUES (DEFAULT)"));
    assert!(statements[1].to_string().contains("THEN DELETE"));
}

#[test]
fn merge_default_facts_distinguish_explicit_default() {
    use crate::SqlWriteColumns;
    let sql = WRITES;
    let mut writes = Vec::new();
    for statement in crate::parse_postgres_sql(sql).unwrap() {
        crate::statements::writes::collect(&statement, &mut writes);
    }
    assert_eq!(writes.len(), 5);
    for i in [0, 1, 3] {
        assert!(writes[i].default_values);
        assert_eq!(writes[i].columns, SqlWriteColumns::Positional(None));
        assert!(writes[i].positional_defaults.is_empty());
    }
    assert!(!writes[4].default_values);
    assert_eq!(writes[4].columns, SqlWriteColumns::Positional(Some(1)));
    assert_eq!(writes[4].positional_defaults, [true]);
}

const WRITES: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/merge-default/writes.sql"
));

#[test]
fn merge_default_direct_checker_keeps_other_actions() {
    use crate::dml::{find_generated_column_writes, GeneratedTable, GeneratedTableColumns};
    let mut catalog = GeneratedTableColumns::default();
    catalog.insert_table(GeneratedTable {
        name: "iris_bins".into(),
        generated: ["id".into(), "tally".into()].into_iter().collect(),
        column_order: Some(vec!["id".into(), "tally".into()]),
    });
    let writes = find_generated_column_writes(WRITES, &catalog);
    assert_eq!(writes.len(), 1);
    assert_eq!(writes[0].column, "tally");
}
