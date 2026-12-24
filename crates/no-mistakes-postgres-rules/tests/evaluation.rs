use no_mistakes_postgres_rules::HistoryCache;
use no_mistakes_postgres_rules::{
    constraint_validate, require_fk_on_delete, require_named_constraints,
};
use no_mistakes_postgres_sql::{extract_migration_facts, SqlSchemaFileFacts};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

fn load_facts(rule: &str, scenario: &str) -> (PathBuf, SqlSchemaFileFacts) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules")
        .join(rule)
        .join("fixture")
        .join(scenario);
    let facts = read_migration(root.join("migrations/001.sql"));
    (root, facts)
}

fn read_migration(path: PathBuf) -> SqlSchemaFileFacts {
    let sql = std::fs::read_to_string(&path).unwrap();
    let mut facts = extract_migration_facts(&sql);
    facts.set_path(path);
    facts
}

fn targets(findings: &[RuleFinding]) -> Vec<&str> {
    findings
        .iter()
        .map(|finding| finding.target.as_deref().unwrap())
        .collect()
}

#[test]
fn pairs_named_not_valid_constraints_with_validation() {
    let (root, facts) = load_facts(constraint_validate::RULE_ID, "fail-set-null-columns");
    let findings = constraint_validate::evaluate(&root, &[&facts], &HistoryCache::default());
    assert_eq!(
        targets(&findings),
        ["child.child_topic_result_fk", "child.child_other_fk"]
    );
    assert!(findings
        .iter()
        .all(|finding| finding.file == "migrations/001.sql"));

    let (root, facts) = load_facts(constraint_validate::RULE_ID, "pass-set-null-columns");
    assert!(constraint_validate::evaluate(&root, &[&facts], &HistoryCache::default()).is_empty());
}

#[test]
fn reports_unnamed_alter_table_constraints() {
    for (scenario, target) in [
        ("fail-fk", "children.FOREIGN KEY"),
        ("fail-check", "children.CHECK"),
        ("fail-do-block", "children.FOREIGN KEY"),
    ] {
        let (root, facts) = load_facts(require_named_constraints::RULE_ID, scenario);
        let findings = require_named_constraints::evaluate(&root, &[&facts]);
        assert_eq!(targets(&findings), [target], "{scenario}");
    }
    let (root, facts) = load_facts(require_named_constraints::RULE_ID, "pass");
    assert!(require_named_constraints::evaluate(&root, &[&facts]).is_empty());
}

#[test]
fn requires_effective_foreign_key_delete_actions() {
    for (scenario, target) in [
        ("fail", "children.parent_id"),
        ("fail-no-action", "children.parent_id"),
        ("fail-alter", "children.parent_id"),
        ("fail-do-block", "children.parent_id"),
    ] {
        let (root, facts) = load_facts(require_fk_on_delete::RULE_ID, scenario);
        let findings = require_fk_on_delete::evaluate(&root, &[&facts]);
        assert_eq!(targets(&findings), [target], "{scenario}");
        assert_eq!(findings[0].rule, require_fk_on_delete::RULE_ID);
    }
    let (root, facts) = load_facts(require_fk_on_delete::RULE_ID, "pass");
    assert!(require_fk_on_delete::evaluate(&root, &[&facts]).is_empty());
}

#[test]
fn pairs_constraints_across_files_by_table_and_name() {
    let (root, additions) = load_facts(constraint_validate::RULE_ID, "cross-file");
    let validations = read_migration(root.join("migrations/002.sql"));

    let findings =
        constraint_validate::evaluate(&root, &[&additions, &validations], &HistoryCache::default());
    let locations: Vec<_> = findings
        .iter()
        .map(|finding| {
            (
                finding.target.as_deref(),
                finding.file.as_str(),
                finding.line,
            )
        })
        .collect();
    assert_eq!(
        locations,
        [
            (Some("children.child_pending"), "migrations/001.sql", 2),
            (Some("parents.child_pending"), "migrations/002.sql", 2),
        ]
    );
}

#[test]
fn constraint_validation_accepts_matched_additions_and_validations() {
    for scenario in [
        "pass",
        "pass-do-block",
        "pass-set-null",
        "pass-postgres-regress",
    ] {
        let (root, facts) = load_facts(constraint_validate::RULE_ID, scenario);
        assert!(
            constraint_validate::evaluate(&root, &[&facts], &HistoryCache::default()).is_empty(),
            "{scenario}"
        );
    }
}

#[test]
fn unmatched_additions_and_orphan_validations_keep_their_identity() {
    for (scenario, target) in [
        ("fail-missing", "comments.comments_body_check"),
        ("fail-do-missing", "comments.comments_body_check"),
        ("fail-orphan", "comments.comments_body_check"),
    ] {
        let (root, facts) = load_facts(constraint_validate::RULE_ID, scenario);
        let findings = constraint_validate::evaluate(&root, &[&facts], &HistoryCache::default());
        assert_eq!(targets(&findings), [target], "{scenario}");
        assert_eq!(findings[0].file, "migrations/001.sql");
    }
}
