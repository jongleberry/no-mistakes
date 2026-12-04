use super::evaluate_query;
use no_mistakes_postgres_engine::SchemaCatalog;
use no_mistakes_postgres_sql::parse_postgres_sql;
use sqlparser::ast::Statement;
use std::collections::BTreeMap;
use std::path::Path;

#[test]
fn threshold_absence_rewrites_require_physical_correlated_key_only_queries() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-grouping-not-aggregation/fixture/existence-boundaries",
    );
    let catalog =
        SchemaCatalog::from_json(&std::fs::read_to_string(root.join("schema.json")).unwrap())
            .unwrap();
    let expected: BTreeMap<String, usize> =
        serde_json::from_str(&std::fs::read_to_string(root.join("expected.json")).unwrap())
            .unwrap();
    let actual = expected
        .keys()
        .map(|name| {
            let sql = std::fs::read_to_string(root.join(format!("{name}.sql"))).unwrap();
            let statements =
                parse_postgres_sql(&sql).unwrap_or_else(|error| panic!("{name}: {error}"));
            let [Statement::Query(query)] = statements.as_slice() else {
                panic!("{name}: expected one query")
            };
            let findings: Vec<_> = evaluate_query(query, &catalog, &[])
                .into_iter()
                .filter(|finding| {
                    finding.code == "aggregate-existence-test"
                        && finding.message.starts_with("MAX ")
                })
                .collect();
            for finding in &findings {
                assert!(
                    finding.message.contains("preserve the original NOT EXISTS"),
                    "{name}: {}",
                    finding.message
                );
                assert!(
                    finding.message.contains("threshold IS NOT NULL"),
                    "{name}: {}",
                    finding.message
                );
            }
            (name.clone(), findings.len())
        })
        .collect::<BTreeMap<_, _>>();
    assert_eq!(actual, expected);
}
