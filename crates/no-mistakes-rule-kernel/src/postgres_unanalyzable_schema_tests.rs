use crate::finding::RuleFinding;
use crate::postgres_unanalyzable_schema::{diagnostic, parse_gap, uses_ddl_projection, RULE_IDS};

#[test]
fn parse_gap_matches_generated_diagnostic_with_optional_prefix() {
    assert!(uses_ddl_projection("postgres-fk-index"));
    assert!(!uses_ddl_projection("postgres-sql-statement-policy"));
    let rule = RULE_IDS[0];
    let body = diagnostic("migrations/001.sql", 12, "ALTER TABLE", rule);
    let finding = RuleFinding {
        causes: Vec::new(),
        rule: rule.to_owned(),
        file: "migrations/001.sql".to_owned(),
        line: 12,
        message: format!("team note: {body}"),
        import: None,
        target: Some("ALTER TABLE".to_owned()),
        uncovered_lines: Vec::new(),
    };
    assert_eq!(parse_gap(&finding), Some(("ALTER TABLE", "team note: ")));

    let mut non_matching = finding.clone();
    non_matching.message = "unrelated finding".to_owned();
    assert_eq!(parse_gap(&non_matching), None);

    let mut unknown_rule = finding.clone();
    unknown_rule.rule = "other-rule".to_owned();
    assert_eq!(parse_gap(&unknown_rule), None);

    let mut no_target = finding;
    no_target.target = None;
    assert_eq!(parse_gap(&no_target), None);
}

#[test]
fn execute_policy_advice_preserves_the_statement_and_names_the_rewrite() {
    let rule = "postgres-sql-statement-policy";
    let message = diagnostic("audit.sql", 5, "execute command_text", rule);
    assert!(message.contains("`execute command_text`"));
    assert!(message.contains("static statement for each SQL shape"));
    assert!(!diagnostic("audit.sql", 5, "EXECUTED", rule).contains("replace EXECUTE"));
}
