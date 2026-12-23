use super::{column_label, evaluate_statements};
use no_mistakes_postgres_engine::{SchemaCatalog, SqlStatementFileFacts};
use no_mistakes_postgres_sql::statements::{
    extract_sql_statement_facts_with_policy, SqlFactPosition, SqlFactSite, SqlLocationDemand,
    SqlVariantLocations, StatementPolicySources,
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

#[test]
fn source_columns_use_owned_foreign_text_and_propagate_missing_sources() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/postgres-facts/grouping/fixture");
    let foreign = root.join("exact-origins.ts");
    let path = root.join("executed.sql");
    let source = FsSources.read_path(&path).unwrap();
    let foreign_text = FsSources.read_path(&foreign).unwrap();
    let offset = foreign_text.find("SELECT DISTINCT").unwrap();
    let expected = foreign_text[..offset]
        .rsplit('\n')
        .next()
        .unwrap()
        .chars()
        .count()
        + 1;
    let site = SqlFactSite::Grouping(0, 0);
    let mut record = SqlStatementFileFacts::default();
    let mut locations = SqlVariantLocations::default();
    locations.positions.insert(
        site.clone(),
        SqlFactPosition {
            sql_line: 1,
            sql_column: 1,
            source_line: 1,
            source_offset: Some(offset),
            source_path: Some(foreign),
            inserted_line: None,
        },
    );
    record.variant_locations = Some(locations);
    assert_eq!(
        column_label(&record, site.clone(), 7, &path, &source, &FsSources).unwrap(),
        format!("source column {expected}")
    );
    let position = record
        .variant_locations
        .as_mut()
        .unwrap()
        .positions
        .get_mut(&site)
        .unwrap();
    position.source_path = Some(root.join("missing-origin.ts"));
    assert!(column_label(&record, site.clone(), 7, &path, &source, &FsSources).is_err());
    record
        .variant_locations
        .as_mut()
        .unwrap()
        .positions
        .get_mut(&site)
        .unwrap()
        .source_path = None;
    record
        .variant_locations
        .as_mut()
        .unwrap()
        .positions
        .get_mut(&site)
        .unwrap()
        .source_offset = Some(usize::MAX);
    assert_eq!(
        column_label(&record, site.clone(), 7, &path, &source, &FsSources).unwrap(),
        "SQL column 7"
    );
    record.variant_locations = None;
    assert_eq!(
        column_label(&record, site, 7, &path, &source, &FsSources).unwrap(),
        "SQL column 7"
    );
}

#[test]
fn evaluate_statements_formats_findings_with_column_labels() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-grouping-not-aggregation/fixture/shared-walk");
    let catalog =
        SchemaCatalog::from_json(&std::fs::read_to_string(root.join("schema.json")).unwrap())
            .unwrap();
    let path = root.join("queries.sql");
    let source = std::fs::read_to_string(&path).unwrap();
    let facts = extract_sql_statement_facts_with_policy(
        &source,
        false,
        None,
        SqlLocationDemand::Full,
        StatementPolicySources {
            collect_grouping: true,
            ..Default::default()
        },
        false,
    );
    let findings = evaluate_statements(
        &[facts],
        &path,
        "queries.sql",
        &source,
        &FsSources,
        &catalog,
    )
    .unwrap();
    let summary: Vec<_> = findings
        .iter()
        .map(|item| {
            (
                item.finding.line,
                item.finding.target.as_deref(),
                item.finding.message.contains("(SQL column "),
            )
        })
        .collect();
    assert_eq!(
        summary,
        vec![
            (1, Some("aggregate-existence-test"), true),
            (4, Some("distinct-join-filter"), true),
            (8, Some("distinct-over-unique-key"), true),
        ]
    );
}
