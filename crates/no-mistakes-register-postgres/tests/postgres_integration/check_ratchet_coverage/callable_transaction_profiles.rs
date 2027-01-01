use no_mistakes_core::check_ratchet::profile_id;
use no_mistakes_core::codebase::postgres_analysis::options::EmbeddedSqlOptions;
use no_mistakes_core::config::v2::schema::RuleDef;

#[test]
fn callable_transactions_do_not_change_profile_ids() {
    // Saved baselines record these IDs, so the option must not change them.
    let followed = EmbeddedSqlOptions {
        follow_callable_transactions: true,
        ..Default::default()
    };
    let unfollowed = EmbeddedSqlOptions::default();
    assert!(!unfollowed.follow_callable_transactions);
    assert_eq!(profile_id(&followed, false), profile_id(&unfollowed, false));
}

#[test]
fn rules_that_differ_in_callable_transactions_have_their_own_profile_ids() {
    let rule_profile = |id: &str| {
        let yaml = format!(
            "rule: {id}\nscope: repository\noptions:\n  importSpecifier: '@example/db'\n  executorNames: [query]\n"
        );
        let rule: RuleDef = serde_yaml::from_str(&yaml).unwrap();
        no_mistakes_register_postgres::postgres::embedded_profile_for_rule(&rule).unwrap()
    };
    let written_rows = rule_profile("postgres-lock-written-rows-only");
    assert!(written_rows.follow_callable_transactions);
    for id in ["postgres-lock-inventory", "postgres-lock-reason"] {
        let other = rule_profile(id);
        assert!(!other.follow_callable_transactions);
        assert_ne!(profile_id(&written_rows, false), profile_id(&other, false));
    }
}
