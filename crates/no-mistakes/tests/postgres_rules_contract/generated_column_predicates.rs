use super::{run_filesystem_rules, Path};

#[test]
fn prepared_predicates_keep_generated_column_ownership_and_query_locations() {
    let cases = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-generated-column-predicates/fixture");
    let findings = run_filesystem_rules(&cases.join("fail"), None).unwrap();
    let files: Vec<_> = findings.iter().map(|f| f.file.as_str()).collect();
    assert_eq!(
        files,
        [
            "sql/between.sql",
            "sql/order.sql",
            "sql/standalone-table.sql",
            "sql/where.sql"
        ]
    );
    for finding in &findings {
        assert_eq!(finding.rule, "postgres-generated-column-predicates");
        assert_eq!(finding.target.as_deref(), Some("created_at"));
        assert!(finding.message.contains("orders.created_at"));
    }
    assert_eq!(findings[2].line, 2);
    assert_eq!(findings[3].line, 1);
    assert!(findings[3].message.contains("WHERE filters"));
    let pass = run_filesystem_rules(&cases.join("pass"), None).unwrap();
    assert!(pass.is_empty(), "{pass:?}");
}
