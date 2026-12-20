use super::evaluate_statements;
use no_mistakes_postgres_engine::embedded_dml::embedded_call_facts_with_policy;
use no_mistakes_postgres_engine::{
    extract_embedded_sql_from_source, EmbeddedSqlOptions, SchemaCatalog, SqlStatementFileFacts,
    TrustedSqlTag,
};
use no_mistakes_postgres_sql::statements::{
    extract_sql_statement_facts_with_policy, SqlLocationDemand, StatementPolicySources,
};
use no_mistakes_rule_kernel::source_access::RuleSources;
use std::path::{Path, PathBuf};
use std::sync::Arc;

struct FsSources;

impl RuleSources for FsSources {
    fn read_path(&self, path: &Path) -> Result<Arc<str>, Arc<std::io::Error>> {
        std::fs::read_to_string(path)
            .map(Arc::<str>::from)
            .map_err(Arc::new)
    }

    fn read_source_path(&self, path: &Path) -> Result<Arc<str>, Arc<std::io::Error>> {
        self.read_path(path)
    }
}

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-grouping-not-aggregation/fixture")
}

fn load_catalog() -> SchemaCatalog {
    let json = std::fs::read_to_string(fixture().join("schema.json")).unwrap();
    SchemaCatalog::from_json(&json).unwrap()
}

fn assert_complete_sibling_findings(
    records: &[SqlStatementFileFacts],
    path: &Path,
    rel: &str,
    source: &str,
    kind: &str,
) {
    let catalog = load_catalog();
    assert_eq!(records.len(), 1);
    for record in records {
        assert!(record.parse_failed);
        assert_eq!(record.grouping_queries.len(), 2);
    }
    let findings = evaluate_statements(records, path, rel, source, &FsSources, &catalog).unwrap();
    let mut lines = Vec::new();
    for item in findings {
        assert_eq!(
            item.finding.target.as_deref(),
            Some("distinct-over-unique-key")
        );
        let record = &records[item.statement_index];
        let line = record
            .variant_locations
            .as_ref()
            .and_then(|locations| locations.position(item.site))
            .map_or(item.finding.line, |position| position.source_line);
        lines.push(line);
    }
    lines.sort_unstable();
    let expected: serde_json::Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-grouping-not-aggregation/fixture/recovery/expected.json"
    )))
    .unwrap();
    assert_eq!(serde_json::to_value(lines).unwrap(), expected[kind]);
}

#[test]
fn native_recovery_reports_only_complete_siblings() {
    let path = fixture().join("recovery/raw/recovery-controls.sql");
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
    assert_complete_sibling_findings(
        &[facts],
        &path,
        "recovery/raw/recovery-controls.sql",
        sql,
        "raw",
    );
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
    assert_complete_sibling_findings(
        &records,
        &path,
        "recovery/src/recovery-controls.ts",
        source,
        "embedded",
    );
}
