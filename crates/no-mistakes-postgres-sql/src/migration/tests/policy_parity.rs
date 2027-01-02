use super::extract_migration_facts;
use crate::{parse, statements};

#[test]
fn supplemental_policy_skips_plain_dml_but_keeps_settings_and_later_bodies() {
    let query = include_str!(
        "../../../../../fixtures/rules/postgres-migration-statement-lines/single-query.sql"
    );
    let setting = include_str!(
        "../../../../../fixtures/rules/postgres-migration-statement-lines/query-settings.sql"
    );
    let batch = include_str!(
        "../../../../../fixtures/rules/postgres-migration-statement-lines/query-batch.sql"
    );
    statements::work::begin();
    let plain = statements::extract_sql_statement_facts(query);
    assert_eq!(statements::work::finish().policy_tokenizations, 0);
    assert_eq!(plain.inserts.len(), 1);
    assert!(plain
        .function_calls
        .iter()
        .any(|call| call.name_parts == ["lower"]));

    statements::work::begin();
    let settings = statements::extract_sql_statement_facts(setting);
    assert_eq!(statements::work::finish().policy_tokenizations, 1);
    assert_eq!(settings.setting_uses[0].name, "search_path");
    let nested = statements::extract_sql_statement_facts(batch);
    assert!(locations(&nested.statement_kinds).contains(&("CREATE TABLE", 3)));
}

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
