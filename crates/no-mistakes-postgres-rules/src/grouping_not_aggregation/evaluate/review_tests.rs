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

fn catalog() -> SchemaCatalog {
    let json = std::fs::read_to_string(fixture().join("schema.json")).unwrap();
    SchemaCatalog::from_json(&json).unwrap()
}

fn assert_review_findings(
    records: &[SqlStatementFileFacts],
    path: &Path,
    rel: &str,
    source: &str,
    kind: &str,
) {
    let catalog = catalog();
    for record in records {
        assert!(!record.parse_failed, "{record:?}");
    }
    let findings = evaluate_statements(records, path, rel, source, &FsSources, &catalog).unwrap();
    let mut actual = Vec::new();
    for item in findings {
        let record = &records[item.statement_index];
        let position = record
            .variant_locations
            .as_ref()
            .unwrap()
            .position(item.site)
            .unwrap();
        let code = item.finding.target.as_deref().unwrap();
        assert_eq!(code, "aggregate-existence-test");
        assert!(
            item.finding.message.contains("threshold IS NOT NULL"),
            "{}",
            item.finding.message
        );
        assert!(
            item.finding
                .message
                .contains("preserve the original NOT EXISTS"),
            "{}",
            item.finding.message
        );
        if (kind == "raw" && position.source_line == 88)
            || (kind == "embedded" && [124, 128].contains(&position.source_line))
        {
            for guard in [
                "AND EXISTS",
                "non-NULL MAX input",
                "physical outer table",
                "every grouping key",
                "independently",
                "HAVING rowset",
            ] {
                assert!(
                    item.finding.message.contains(guard),
                    "{}",
                    item.finding.message
                );
            }
        }
        actual.push((position.source_line, code.to_string()));
    }
    actual.sort();
    let expected: serde_json::Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-grouping-not-aggregation/fixture/review/expected.json"
    )))
    .unwrap();
    assert_eq!(serde_json::to_value(actual).unwrap(), expected[kind]);
}

#[test]
fn raw_review_controls_only_report_guarded_absence_rewrites() {
    let path = fixture().join("review/raw/review-controls.sql");
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-grouping-not-aggregation/fixture/review/raw/review-controls.sql"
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
    assert_review_findings(
        &[facts],
        &path,
        "review/raw/review-controls.sql",
        sql,
        "raw",
    );
}

#[test]
fn embedded_review_controls_only_report_guarded_absence_rewrites() {
    let path = fixture().join("review/src/review-controls.ts");
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-grouping-not-aggregation/fixture/review/src/review-controls.ts"
    ));
    let options = EmbeddedSqlOptions::configured("db", &["query".into()]).with_trusted_sql_tags(&[
        TrustedSqlTag {
            module: "db".into(),
            name: "sql".into(),
        },
    ]);
    let embedded = extract_embedded_sql_from_source(&path, source, &options);
    assert_eq!(embedded.calls.len(), 20);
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
    assert_review_findings(
        &records,
        &path,
        "review/src/review-controls.ts",
        source,
        "embedded",
    );
}
