use super::extract_migration_facts;
use crate::{parse, statements};

#[test]
fn recovered_policy_lines_match_with_and_without_schema_projection() {
    let sql = include_str!(
        "../../../../../fixtures/rules/postgres-migration-statement-lines/policy-parity.sql"
    );
    let schema = extract_migration_facts(sql);
    let direct = statements::extract_sql_statement_facts(sql);
    assert_eq!(
        locations(&direct.statement_kinds),
        locations(&schema.statement_kinds)
    );
    let prepared = parse::PreparedSql::new(sql);
    let (located, functions) = parse::partition_function_sources(
        parse::parse_postgres_sql_lenient_with_sources(sql, prepared.normalized()),
    );
    let sources: Vec<_> = located
        .iter()
        .map(|located| {
            located
                .source
                .clone()
                .or_else(|| located.chunk_tokens.clone())
        })
        .collect();
    let parsed: Vec<_> = located
        .into_iter()
        .map(|located| located.statement)
        .collect();
    let collect = |schema| {
        statements::extract_from_parsed_with_recovered_placeholders(
            sql,
            &prepared,
            &parsed,
            true,
            false,
            None,
            statements::StatementPolicySources {
                tokens: Some(&sources),
                schema,
                functions: &functions,
                ..Default::default()
            },
        )
    };
    // Enabling the schema rule must not alter existing statement-only report lines.
    assert_eq!(
        locations(&collect(None).statement_kinds),
        locations(&collect(Some(&schema)).statement_kinds)
    );
    assert_eq!(
        schema
            .add_columns
            .iter()
            .map(|column| column.line)
            .collect::<Vec<_>>(),
        [5, 9, 16, 20]
    );
}

fn locations(facts: &[crate::SqlStatementKind]) -> Vec<(&str, usize)> {
    let mut locations: Vec<_> = facts
        .iter()
        .map(|fact| (fact.kind.as_str(), fact.line))
        .collect();
    locations.sort_unstable();
    locations
}

#[test]
fn clause_sites_match_in_schema_and_shared_statement_projections() {
    let sql = include_str!(
        "../../../../../fixtures/rules/postgres-migration-statement-lines/policy-clauses.sql"
    );
    let schema = extract_migration_facts(sql);
    let direct = statements::extract_sql_statement_facts(sql);
    for uses in [&schema.clause_uses, &direct.clause_uses] {
        let mut sites = uses
            .iter()
            .map(|used| (used.line, used.clause.name()))
            .collect::<Vec<_>>();
        sites.sort_unstable();
        assert_eq!(
            sites,
            [
                (4, "create-extension-version"),
                (6, "drop-cascade"),
                (6, "drop-cascade"),
                (8, "drop-cascade"),
                (11, "drop-cascade"),
                (12, "drop-cascade"),
                (14, "drop-cascade"),
                (18, "drop-cascade"),
                (19, "create-extension-version"),
                (23, "create-extension-version"),
                (29, "create-extension-version"),
            ]
        );
        let columns: Vec<_> = uses
            .iter()
            .filter_map(|used| (used.line == 6).then_some(used.column))
            .collect();
        assert_eq!(columns, [36, 59]);
    }
}

#[test]
fn prepared_policy_projection_preserves_transaction_order_and_source_lines() {
    let sql =
        include_str!("../../../../../fixtures/postgres-facts/migration-policy-api/transaction.sql");
    let statements = crate::parse::parse_postgres_sql(sql).unwrap();
    let tokens =
        sqlparser::tokenizer::Tokenizer::new(&sqlparser::dialect::PostgreSqlDialect {}, sql)
            .tokenize_with_location()
            .unwrap();
    let statements_tokens = tokens
        .split_inclusive(|token| token.token == sqlparser::tokenizer::Token::SemiColon)
        .collect::<Vec<_>>();
    let facts = super::super::policy_facts(sql, &statements, &statements_tokens);
    let kinds = facts
        .statement_kinds
        .iter()
        .map(|kind| (kind.line, kind.kind.as_str()))
        .collect::<Vec<_>>();
    assert_eq!(
        kinds,
        [
            (1, "BEGIN"),
            (2, "CREATE TABLE"),
            (3, "SAVEPOINT"),
            (4, "CREATE INDEX"),
            (5, "ROLLBACK TO SAVEPOINT"),
            (6, "COMMIT"),
        ]
    );
}
