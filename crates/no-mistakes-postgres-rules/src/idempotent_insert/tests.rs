use super::*;

fn fixture(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-idempotent-insert/fixture")
        .join(name)
}

#[test]
fn compile_options_default_checks_on() {
    let compiled = Policy::from(&Options::default());
    assert!(compiled.check_convergence);
    assert!(compiled.check_volatility);
    assert!(compiled.check_arbiter);
    assert!(compiled.check_triggers);
    assert!(compiled.check_generated);
    assert!(compiled.scan_embedded);
    assert!(compiled.replay_safe.is_empty());
}

#[test]
fn overrides_limit_replay_checks_and_preserve_trigger_metadata() {
    let compiled = Policy::from(&Options {
        scan_embedded: false,
        check_convergence: false,
        check_volatility: false,
        check_arbiter: false,
        check_triggers: false,
        check_generated: false,
        replay_safe_trigger_functions: vec!["audit".into()],
        trigger_written_columns: [("audit".into(), vec!["id".into()])].into(),
        ..Default::default()
    });
    assert_eq!(compiled.checks(), ["replay-guard"]);
    assert!(!compiled.scan_embedded);
    assert!(!compiled.check_convergence);
    assert!(!compiled.check_volatility);
    assert!(!compiled.check_arbiter);
    assert!(!compiled.check_triggers);
    assert!(!compiled.check_generated);
    let only_volatility = Policy::from(&Options {
        check_volatility: false,
        ..Default::default()
    });
    assert!(only_volatility.check_convergence);
    assert!(!only_volatility.check_volatility);
    assert!(only_volatility.check_arbiter);
    assert!(only_volatility.check_triggers);
    assert!(only_volatility.check_generated);
    assert_eq!(compiled.replay_safe, ["audit"]);
    assert!(compiled
        .trigger_writes
        .iter()
        .any(|(name, columns)| name == "audit" && columns == &["id".to_string()]));
}

#[test]
fn drop_position_ignores_comments_strings_and_quoted_keyword_names() {
    let root = fixture("pass-trigger-drop-keywords-in-comments");
    let sql = std::fs::read_to_string(root.join("sql/001.sql")).unwrap();
    let mut facts = no_mistakes_postgres_engine::statements::extract_sql_statement_facts(&sql);
    facts.path = root.join("sql/001.sql");
    assert_eq!(facts.triggers[0].line, 1);
    assert_eq!(facts.triggers[1].line, 4);
    let policy = Policy::from(&Options::default());
    let triggers = policy.triggers([&facts]);
    assert_eq!(triggers.len(), 2);
    let evaluation = Evaluation::new(&policy, &[], &triggers, true);
    assert!(evaluation.final_triggers().is_empty());
}

#[test]
fn replay_evaluation_uses_the_volatile_assignment_site() {
    let sql = std::fs::read_to_string(fixture("fail-volatile").join("sql/001.sql")).unwrap();
    let facts = no_mistakes_postgres_engine::extract_sql_statement_facts(&sql);
    let policy = Policy::from(&Options::default());
    let mut results = Vec::new();
    Evaluation::new(&policy, &[], &[], true)
        .evaluate("sql/001.sql", &facts, |_, finding| results.push(finding));
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].rule, RULE_ID);
    assert_eq!(results[0].line, 1);
    assert!(results[0].message.contains("volatile value (now)"));
}
