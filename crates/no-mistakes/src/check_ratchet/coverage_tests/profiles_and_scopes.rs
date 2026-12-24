use super::super::{profile_id, BaselineCoverage, BaselineEntry};
use crate::codebase::check_facts::CheckFactPlan;
use crate::codebase::postgres_analysis::identifier_plan::SqlIdentifierScan;
use crate::codebase::postgres_analysis::options::{
    EmbeddedSqlOptions, SqlIdentifierAssertion, TrustedSqlTag,
};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use std::collections::BTreeSet;
use std::path::Path;

#[test]
fn profile_ids_unchecked_memberships_helper_lines_and_policy_validation() {
    let base = EmbeddedSqlOptions::default();
    let max_id = profile_id(&base, false);
    let low_id = profile_id(&base, true);
    assert_ne!(max_id, low_id);

    let full = EmbeddedSqlOptions {
        import_specifier: "@example/db".to_string(),
        executor_names: vec!["query".to_string()],
        exclude_executor_names: vec!["raw".to_string()],
        executor_factory_names: vec!["makeDb".to_string()],
        executor_syntax: crate::codebase::postgres::ExecutorSyntax {
            tagged_templates: true,
            ..Default::default()
        },
        executor_type_names: vec!["Db".to_string()],
        transaction_executor_type_names: vec!["Tx".to_string()],
        executor_option_properties: vec!["tx".to_string()],
        trusted_sql_tags: vec![TrustedSqlTag {
            module: "@example/db".to_string(),
            name: "sql".to_string(),
        }],
        raw_sql_tags: vec![TrustedSqlTag {
            module: "@example/db".to_string(),
            name: "raw".to_string(),
        }],
        sql_identifier_assertions: vec![SqlIdentifierAssertion {
            module: "@example/db".to_string(),
            name: "ident".to_string(),
            allowlist_argument: 1,
        }],
        sql_literal_helpers: vec!["@example/db#lit".to_string()],
        track_transaction_helpers: true,
        preserve_sql_receiver_identity: true,
        track_share_lock_writes: true,
        follow_callable_transactions: true,
        track_runtime_loop_appends: true,
        track_lookup_key_bindings: true,
        track_redundant_prelocks: true,
        track_explain_write_rollback: true,
        track_explain_factory_handles: true,
        track_explain_factory_disposal: true,
        exact_constant_origins: true,
        track_composed_builders: false,
    };
    assert_ne!(profile_id(&full, false), max_id);
    let mut callable = full.clone();
    callable.executor_syntax = Default::default();
    assert_ne!(profile_id(&full, false), profile_id(&callable, false));
    let ordinary = EmbeddedSqlOptions {
        preserve_sql_receiver_identity: false,
        ..full.clone()
    };
    assert_eq!(profile_id(&full, false), profile_id(&ordinary, false));
    // Saved baselines record these IDs, so the option must not change them.
    let unfollowed = EmbeddedSqlOptions {
        follow_callable_transactions: false,
        ..full.clone()
    };
    assert_eq!(profile_id(&full, false), profile_id(&unfollowed, false));
    // Without it, the rules that differ in this option still have their own IDs.
    let rule_profile = |id: &str| {
        let yaml = format!(
            "rule: {id}\nscope: repository\noptions:\n  importSpecifier: '@example/db'\n  executorNames: [query]\n"
        );
        let rule: RuleDef = serde_yaml::from_str(&yaml).unwrap();
        crate::codebase::postgres::embedded_profile_for_rule(&rule).unwrap()
    };
    let written_rows = rule_profile("postgres-lock-written-rows-only");
    assert!(written_rows.follow_callable_transactions);
    for id in ["postgres-lock-inventory", "postgres-lock-reason"] {
        let other = rule_profile(id);
        assert!(!other.follow_callable_transactions);
        assert_ne!(profile_id(&written_rows, false), profile_id(&other, false));
    }

    let root = Path::new("/repo");
    let rule: RuleDef =
        serde_yaml::from_str("rule: postgres-no-offset\nscope: repository\n").unwrap();
    let mut config = NoMistakesConfig {
        rules: vec![rule],
        ..Default::default()
    };
    let mut plan = CheckFactPlan {
        postgres_dml: true,
        ..Default::default()
    };
    plan.sql_identifier_profiles.insert(
        full.clone(),
        vec![SqlIdentifierScan::new(
            root,
            &config,
            &config.rules[0],
            0,
            &["src/*.ts".to_string()],
            &[],
        )
        .unwrap()],
    );
    let coverage = BaselineCoverage::planned(root, &config, &plan).unwrap();
    let profiles = BTreeSet::from([profile_id(&full, false), profile_id(&full, true)]);
    let mixed = BaselineEntry {
        kind: "unproven-query".to_string(),
        file: "src/a.ts".to_string(),
        fingerprint: "a".repeat(32),
        count: 1,
        analysis_profiles: profiles.clone(),
    };
    assert!(!coverage.checked(&mixed));
    let (report, unchecked) = super::super::BaselineReport::compare(
        "b.json".into(),
        vec![mixed.clone()],
        vec![],
        &coverage,
    );
    assert!(report.stale.is_empty());
    let retained = report.document(false, unchecked);
    assert_eq!(
        retained.entries[0].analysis_profiles,
        BTreeSet::from([profile_id(&full, false)])
    );
    let native_fallback = BaselineEntry {
        kind: "unanalyzable".to_string(),
        file: "db/a.sql".to_string(),
        fingerprint: "b".repeat(32),
        count: 1,
        analysis_profiles: BTreeSet::new(),
    };
    assert!(coverage.checked(&native_fallback));

    let site = super::super::BaselineSite {
        diagnostic_file: None,
        kind: "unproven-query".to_string(),
        file: "src/a.ts".to_string(),
        line: Some(1),
        fingerprint: "a".repeat(32),
        legacy_fingerprints: Vec::new(),
        exemption: None,
        message: None,
        analysis_profiles: BTreeSet::from([profile_id(&full, true)]),
    };
    let (report, unchecked) =
        super::super::BaselineReport::compare("b.json".into(), vec![mixed], vec![site], &coverage);
    let doc = report.document(false, unchecked);
    assert_eq!(doc.entries.len(), 1);
    assert_eq!(doc.entries[0].count, 1);
    assert_eq!(doc.entries[0].analysis_profiles, profiles);

    // Helper line numbers do not change fallback advisory fingerprints.
    let sources = crate::codebase::rules::source_store_for_files(&[]);
    let facts = crate::codebase::check_facts::CheckFactMap::default();
    let make_adv = |msg: &str| crate::codebase::rules::RuleFinding {
        rule: "postgres-no-offset".to_string(),
        file: "src/a.ts".to_string(),
        line: 1,
        message: msg.to_string(),
        import: None,
        target: None,
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    };
    let mut sql_fp = super::super::advisories::SqlFingerprints::default();
    let s1 = super::super::advisories::sites(
        root,
        &sources,
        &facts,
        &config,
        &[make_adv("src/a.ts:1: advisory; helper lines [10, 20]")],
        &[],
        &mut sql_fp,
    );
    let s2 = super::super::advisories::sites(
        root,
        &sources,
        &facts,
        &config,
        &[make_adv("src/a.ts:1: advisory; helper lines [15, 25]")],
        &[],
        &mut sql_fp,
    );
    assert_eq!(s1[0].fingerprint, s2[0].fingerprint);
    assert!(s1[0]
        .message
        .as_deref()
        .unwrap()
        .contains("helper lines [10, 20]"));

    for invalid in ["123", "invalid-mode"] {
        let bad_rule: RuleDef = serde_yaml::from_str(&format!(
            "rule: postgres-no-offset\nscope: repository\noptions:\n  unanalyzableSql: {invalid}\n"
        ))
        .unwrap();
        config.rules = vec![bad_rule];
        assert!(config.delegate_sql_gaps_to_baseline().is_err());
    }

    // write_patterns native SQL ratchet scopes cover sqlInclude, include fallback, and invalid globs.
    let write_cfg: NoMistakesConfig = serde_yaml::from_str(
        "baselineRatchet: b.json\nrules:\n  - rule: postgres-no-generated-column-writes\n    scope: repository\n    options:\n      executorNames: []\n      sqlInclude: ['db/*.sql']\n  - rule: postgres-no-generated-column-writes\n    scope: repository\n    options:\n      executorNames: []\n      include: ['migrations/*.sql']\n",
    )
    .unwrap();
    let mut write_plan = CheckFactPlan::default();
    crate::codebase::postgres::configure_prepared_postgres_plan(root, &write_cfg, &mut write_plan)
        .unwrap();
    assert!(write_plan.postgres_native_ratchet_scopes.len() >= 2);

    let bad_glob_cfg: NoMistakesConfig = serde_yaml::from_str(
        "baselineRatchet: b.json\nrules:\n  - rule: postgres-no-offset\n    scope: repository\n    options:\n      executorNames: []\n      sqlInclude: ['[']\n",
    )
    .unwrap();
    let mut bad_plan = CheckFactPlan::default();
    assert!(crate::codebase::postgres::configure_prepared_postgres_plan(
        root,
        &bad_glob_cfg,
        &mut bad_plan
    )
    .is_err());
}
