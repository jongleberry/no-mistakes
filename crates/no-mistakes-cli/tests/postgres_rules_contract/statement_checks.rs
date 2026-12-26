use super::{run_filesystem_rules, Path};

#[test]
fn prepared_test_mutations_keep_source_sites_and_builtin_identity() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-no-test-state-mutation");
    let config = root.join("configs/executed-without-helpers.yml");
    let findings = run_filesystem_rules(&root.join("fixture"), Some(&config)).unwrap();
    let sites: Vec<_> = findings
        .iter()
        .map(|finding| {
            assert_eq!(finding.rule, "postgres-no-test-state-mutation");
            (
                finding.file.as_str(),
                finding.line,
                finding.target.as_deref(),
            )
        })
        .collect();
    let test = "tests/mutations.test.ts";
    assert_eq!(
        sites,
        [
            ("helpers/schema-sql.ts", 3, Some("CREATE TABLE")),
            (test, 4, Some("CREATE TABLE")),
            (test, 5, Some("ALTER TABLE")),
            (test, 6, Some("CREATE VIEW")),
            (test, 7, Some("DROP VIEW")),
            (test, 8, Some("CREATE VIEW")),
            (test, 9, Some("ALTER SYSTEM")),
            (test, 10, Some("session_replication_role")),
            (test, 11, Some("pg_sleep")),
            (test, 12, Some("pg_sleep")),
            (test, 15, Some("TRUNCATE")),
        ]
    );
}

#[test]
fn prepared_locks_keep_the_directive_local_to_the_exempt_call() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-lock-ordering/fixture/fail");
    let findings = run_filesystem_rules(&root, None).unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].rule, "postgres-lock-ordering");
    assert_eq!(findings[0].file, "src/lock.ts");
    assert_eq!(findings[0].line, 4);
    assert_eq!(findings[0].target.as_deref(), Some("lock-ordering"));
}

#[test]
fn prepared_lookups_report_each_repeated_relation_once() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-no-duplicate-keyed-lookups");
    let config = root.join("configs/enabled-sql.yml");
    let findings =
        run_filesystem_rules(&root.join("fixture/scalar-subqueries"), Some(&config)).unwrap();
    let targets: Vec<_> = findings
        .iter()
        .map(|finding| {
            assert_eq!(finding.rule, "postgres-no-duplicate-keyed-lookups");
            assert_eq!(finding.file, "queries/check.sql");
            finding.target.as_deref()
        })
        .collect();
    assert_eq!(targets, [Some("accounts"), Some("profiles")]);
    let safe = run_filesystem_rules(&root.join("fixture/pass"), Some(&config)).unwrap();
    assert!(safe.is_empty(), "{safe:?}");
}

#[test]
fn prepared_shape_policy_keeps_the_public_rule_id_and_function_locations() {
    use no_mistakes::codebase::rules::postgres_sql_shape_policy::RULE_ID;
    assert_eq!(
        RULE_ID,
        no_mistakes_postgres_rules::sql_shape_policy::RULE_ID
    );
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-sql-shape-policy");
    let config = root.join("configs/banned_name_pg_sleep.yml");
    let findings =
        run_filesystem_rules(&root.join("fixture/banned-functions"), Some(&config)).unwrap();
    let lines: Vec<_> = findings
        .iter()
        .map(|finding| {
            assert_eq!(finding.rule, RULE_ID);
            assert_eq!(finding.file, "names.sql");
            assert_eq!(finding.target.as_deref(), Some("banned-function-call"));
            finding.line
        })
        .collect();
    assert_eq!(lines, [1, 2, 3]);
}
