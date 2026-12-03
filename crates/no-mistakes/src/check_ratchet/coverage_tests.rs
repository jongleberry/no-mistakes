use super::{profile_id, BaselineCoverage, BaselineEntry};
use crate::codebase::check_facts::CheckFactPlan;
use crate::codebase::postgres_analysis::identifier_plan::SqlIdentifierScan;
use crate::codebase::postgres_analysis::options::EmbeddedSqlOptions;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use std::collections::BTreeSet;
use std::path::Path;

#[test]
fn coverage_checks_incomplete_low_profiles_and_generic_kinds() {
    let root = Path::new("/repo");
    let rule: RuleDef =
        serde_yaml::from_str("rule: postgres-no-offset\nscope: repository\n").unwrap();
    let config = NoMistakesConfig {
        rules: vec![rule],
        ..Default::default()
    };
    let profile = EmbeddedSqlOptions {
        import_specifier: "@example/db".to_string(),
        executor_names: vec!["execute".to_string()],
        ..Default::default()
    };
    let mut plan = CheckFactPlan::default();
    plan.sql_identifier_profiles.insert(
        profile.clone(),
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

    let low_entry = BaselineEntry {
        kind: "unproven-query".to_string(),
        file: "src/client.ts".to_string(),
        fingerprint: "0".repeat(32),
        count: 1,
        analysis_profiles: BTreeSet::from([profile_id(&profile, true)]),
    };
    assert!(!BaselineCoverage::Incomplete.checked(&low_entry));
    assert!(coverage.checked(&low_entry));

    let unprofiled = BaselineEntry {
        analysis_profiles: BTreeSet::new(),
        ..low_entry.clone()
    };
    assert!(coverage.checked(&unprofiled));

    let custom_kind = BaselineEntry {
        kind: "custom".to_string(),
        analysis_profiles: BTreeSet::new(),
        ..low_entry
    };
    assert!(coverage.checked(&custom_kind));
}

#[test]
fn validate_document_rejects_every_malformed_entry_shape() {
    use super::{io::validate, BaselineDocument, VERSION};
    let valid_entry = BaselineEntry {
        kind: "unanalyzable".to_string(),
        file: "src/a.ts".to_string(),
        fingerprint: "a".repeat(32),
        count: 1,
        analysis_profiles: BTreeSet::new(),
    };
    let check_err = |version, entries| {
        assert!(validate(&BaselineDocument { version, entries }).is_err());
    };
    check_err(VERSION + 1, vec![valid_entry.clone()]);
    check_err(
        VERSION,
        vec![BaselineEntry {
            file: "../escape.ts".to_string(),
            ..valid_entry.clone()
        }],
    );
    check_err(
        VERSION,
        vec![BaselineEntry {
            file: "src//a.ts".to_string(),
            ..valid_entry.clone()
        }],
    );
    check_err(
        VERSION,
        vec![BaselineEntry {
            kind: "unknown-kind".to_string(),
            ..valid_entry.clone()
        }],
    );
    check_err(
        VERSION,
        vec![BaselineEntry {
            kind: "advisory:   ".to_string(),
            ..valid_entry.clone()
        }],
    );
    check_err(
        VERSION,
        vec![BaselineEntry {
            fingerprint: "A".repeat(32),
            ..valid_entry.clone()
        }],
    );
    check_err(
        VERSION,
        vec![BaselineEntry {
            count: 0,
            ..valid_entry.clone()
        }],
    );
    check_err(VERSION, vec![valid_entry.clone(), valid_entry]);
}

#[test]
fn advisory_source_and_offset_helpers_handle_missing_and_invalid_inputs() {
    use crate::codebase::rules::RuleFinding;
    let finding = |rule: &str, target: Option<&str>| RuleFinding {
        rule: rule.to_string(),
        file: "src/a.ts".to_string(),
        line: 1,
        message: "msg".to_string(),
        import: None,
        target: target.map(str::to_string),
        causes: Vec::new(),
    };
    assert_eq!(
        super::advisories::offsets::index(&finding("other-rule", Some("offset"))),
        None
    );
    assert_eq!(
        super::advisories::offsets::index(&finding("postgres-no-offset", None)),
        None
    );
    assert_eq!(
        super::advisories::offsets::index(&finding("postgres-no-offset", Some("offset"))),
        Some(0)
    );
    assert_eq!(
        super::advisories::offsets::index(&finding("postgres-no-offset", Some("offset#2"))),
        Some(1)
    );
    assert_eq!(
        super::advisories::offsets::index(&finding("postgres-no-offset", Some("offset#0"))),
        None
    );
    assert_eq!(
        super::advisories::offsets::index(&finding("postgres-no-offset", Some("offset#bad"))),
        None
    );
    assert_eq!(
        super::advisories::source::without_line_directive("plain code"),
        "plain code"
    );
    assert_eq!(
        super::advisories::source::without_line_directive("foo // no-mistakes-disable-line rule"),
        "foo "
    );
    assert_eq!(
        super::advisories::source::without_line_directive("foo no-mistakes-disable-line rule"),
        "foo no-mistakes-disable-line rule"
    );
    let mut cache = std::collections::BTreeMap::new();
    let sources = crate::codebase::rules::source_store_for_files(&[]);
    assert_eq!(
        super::advisories::source::line_at(
            &mut cache,
            &sources,
            Path::new("/nonexistent"),
            "missing.ts",
            1,
        ),
        ("", None)
    );
}

#[test]
fn profile_ids_retired_profiles_helper_lines_and_policy_validation() {
    use crate::codebase::postgres_analysis::options::{SqlIdentifierAssertion, TrustedSqlTag};
    let base = EmbeddedSqlOptions::default();
    let max_id = profile_id(&base, false);
    let low_id = profile_id(&base, true);
    assert_ne!(max_id, low_id);

    let full = EmbeddedSqlOptions {
        import_specifier: "@example/db".to_string(),
        executor_names: vec!["query".to_string()],
        exclude_executor_names: vec!["raw".to_string()],
        executor_factory_names: vec!["makeDb".to_string()],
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
        track_share_lock_writes: true,
        track_runtime_loop_appends: true,
        track_lookup_key_bindings: true,
        track_redundant_prelocks: true,
        exact_constant_origins: true,
    };
    assert_ne!(profile_id(&full, false), max_id);

    // Entry with a retired profile alongside an active profile is checked (and stale when absent),
    // and matching a site retires the old profile ID from the baseline.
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
    let mixed = BaselineEntry {
        kind: "unproven-query".to_string(),
        file: "src/a.ts".to_string(),
        fingerprint: "a".repeat(32),
        count: 1,
        analysis_profiles: BTreeSet::from(["retired".to_string(), profile_id(&full, true)]),
    };
    assert!(coverage.checked(&mixed));
    let native_fallback = BaselineEntry {
        kind: "unanalyzable".to_string(),
        file: "db/a.sql".to_string(),
        fingerprint: "b".repeat(32),
        count: 1,
        analysis_profiles: BTreeSet::new(),
    };
    assert!(coverage.checked(&native_fallback));

    let site = super::BaselineSite {
        kind: "unproven-query".to_string(),
        file: "src/a.ts".to_string(),
        line: 1,
        fingerprint: "a".repeat(32),
        exemption: None,
        message: None,
        analysis_profiles: BTreeSet::from([profile_id(&full, true)]),
    };
    let (report, unchecked) =
        super::BaselineReport::compare("b.json".into(), vec![mixed], vec![site], &coverage);
    let doc = report.document(false, unchecked);
    assert_eq!(
        doc.entries[0].analysis_profiles,
        BTreeSet::from([profile_id(&full, true)])
    );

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
    };
    let mut sql_fp = super::advisories::SqlFingerprints::default();
    let s1 = super::advisories::sites(
        root,
        &sources,
        &facts,
        &config,
        &[make_adv("src/a.ts:1: advisory; helper lines [10, 20]")],
        &[],
        &mut sql_fp,
    );
    let s2 = super::advisories::sites(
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

    // Non-string unanalyzableSql fails delegate_sql_gaps_to_baseline.
    let bad_rule: RuleDef = serde_yaml::from_str(
        "rule: postgres-no-offset\nscope: repository\noptions:\n  unanalyzableSql: 123\n",
    )
    .unwrap();
    config.rules = vec![bad_rule];
    assert!(config.delegate_sql_gaps_to_baseline().is_err());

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
