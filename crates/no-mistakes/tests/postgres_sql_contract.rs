use no_mistakes::codebase::rules::run_filesystem_rules;
use std::path::Path;

#[test]
fn saved_sql_reaches_the_postgres_sql_crate_through_the_rule_runner() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-no-offset/fixture/fail-sql");
    let findings = run_filesystem_rules(&root, None).unwrap();
    assert!(
        findings
            .iter()
            .any(|finding| finding.rule == "postgres-no-offset" && finding.file == "db/views.sql"),
        "{findings:?}"
    );
}
