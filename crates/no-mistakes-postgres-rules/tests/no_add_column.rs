use no_mistakes_postgres_rules::no_add_column::{self, AllowedMigration};
use no_mistakes_postgres_sql::{extract_migration_facts, SqlSchemaFileFacts};
use no_mistakes_rule_kernel::config_entries::ConfigEntries;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

fn load_scenario(scenario: &str) -> (PathBuf, SqlSchemaFileFacts) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-no-add-column/fixture")
        .join(scenario);
    let path = root.join("migrations/001.sql");
    let sql = std::fs::read_to_string(&path).unwrap();
    let mut facts = extract_migration_facts(&sql);
    facts.set_path(path);
    (root, facts)
}

fn evaluate(
    root: &Path,
    facts: &SqlSchemaFileFacts,
    allowed: &[AllowedMigration],
) -> Vec<RuleFinding> {
    no_add_column::evaluate(root, &[facts], allowed, &ConfigEntries::default())
}

#[test]
fn flags_alter_table_add_column_and_accepts_create_table() {
    let (root, facts) = load_scenario("fail");
    let findings = evaluate(&root, &facts, &[]);
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].rule, no_add_column::RULE_ID);
    assert_eq!(findings[0].file, "migrations/001.sql");
    assert_eq!(findings[0].target.as_deref(), Some("posts.status"));

    let (root, facts) = load_scenario("pass");
    assert!(evaluate(&root, &facts, &[]).is_empty());
}

#[test]
fn matches_exact_allowed_migrations_and_reports_duplicates_and_stale_entries() {
    let (root, facts) = load_scenario("allowed");
    let exact = AllowedMigration {
        path: "migrations/001.sql".to_string(),
        table: "posts".to_string(),
        column: "status".to_string(),
        data_type: "TEXT".to_string(),
        nullable: false,
        default: Some("'draft'".to_string()),
    };
    assert!(evaluate(&root, &facts, std::slice::from_ref(&exact)).is_empty());

    let duplicate = evaluate(&root, &facts, &[exact.clone(), exact.clone()]);
    assert_eq!(duplicate.len(), 1, "{duplicate:#?}");
    assert!(
        duplicate[0]
            .message
            .contains("duplicate postgres-no-add-column allowedMigrations entry"),
        "{duplicate:#?}"
    );

    let stale = AllowedMigration {
        column: "unused".to_string(),
        ..exact
    };
    let findings = evaluate(&root, &facts, &[stale]);
    assert!(
        findings.iter().any(|finding| finding
            .message
            .contains("does not match an allowedMigrations entry")),
        "{findings:#?}"
    );
    assert!(
        findings.iter().any(|finding| {
            finding
                .message
                .contains("stale postgres-no-add-column allowedMigrations entry")
        }),
        "{findings:#?}"
    );
}
