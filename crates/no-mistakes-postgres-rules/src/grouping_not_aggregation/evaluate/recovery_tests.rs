use crate::grouping_not_aggregation::evaluate_query;
use no_mistakes_postgres_engine::embedded_dml::embedded_call_facts_with_policy;
use no_mistakes_postgres_engine::{
    extract_embedded_sql_from_source, EmbeddedSqlOptions, SchemaCatalog, SqlStatementFileFacts,
    TrustedSqlTag,
};
use no_mistakes_postgres_sql::statements::{
    extract_sql_statement_facts_with_policy, SqlFactSite, SqlLocationDemand, StatementPolicySources,
};
use std::path::{Path, PathBuf};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-grouping-not-aggregation/fixture")
}

fn load_catalog() -> SchemaCatalog {
    let json = std::fs::read_to_string(fixture().join("schema.json")).unwrap();
    SchemaCatalog::from_json(&json).unwrap()
}

fn assert_complete_sibling_findings(records: &[SqlStatementFileFacts], kind: &str) {
    let catalog = load_catalog();
    let mut lines = Vec::new();
    assert_eq!(records.len(), 1);
    for record in records {
        assert!(record.parse_failed);
        assert_eq!(record.grouping_queries.len(), 2);
        for (query_index, query) in record.grouping_queries.iter().enumerate() {
            for finding in evaluate_query(&query.query, &catalog, &query.parameter_sites) {
                assert_eq!(finding.code, "distinct-over-unique-key");
                let select_index = query
                    .sites
                    .iter()
                    .position(|site| *site == finding.site)
                    .unwrap();
                let line = record
                    .variant_locations
                    .as_ref()
                    .and_then(|locations| {
                        locations.position(SqlFactSite::Grouping(query_index, select_index))
                    })
                    .map_or(finding.site.0, |position| position.source_line);
                lines.push(line);
            }
        }
    }
    lines.sort();
    let expected: serde_json::Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-grouping-not-aggregation/fixture/recovery/expected.json"
    )))
    .unwrap();
    assert_eq!(serde_json::to_value(lines).unwrap(), expected[kind]);
}

#[test]
fn native_recovery_reports_only_complete_siblings() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-grouping-not-aggregation/fixture/recovery/raw/recovery-controls.sql"
    ));
    let facts = extract_sql_statement_facts_with_policy(
        sql,
        false,
        None,
        SqlLocationDemand::Full,
        StatementPolicySources {
            collect_grouping: true,
            ..Default::default()
        },
        false,
    );
    assert_complete_sibling_findings(&[facts], "raw");
}

#[test]
fn embedded_recovery_reports_only_complete_siblings_at_physical_lines() {
    let path = fixture().join("recovery/src/recovery-controls.ts");
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-grouping-not-aggregation/fixture/recovery/src/recovery-controls.ts"
    ));
    let options = EmbeddedSqlOptions::configured("db", &["query".into()]).with_trusted_sql_tags(&[
        TrustedSqlTag {
            module: "db".into(),
            name: "sql".into(),
        },
    ]);
    let embedded = extract_embedded_sql_from_source(&path, source, &options);
    assert_eq!(embedded.calls.len(), 1);
    let records = embedded_call_facts_with_policy(
        &embedded,
        false,
        false,
        SqlLocationDemand::Full,
        StatementPolicySources {
            collect_grouping: true,
            ..Default::default()
        },
    );
    assert_complete_sibling_findings(&records, "embedded");
}
