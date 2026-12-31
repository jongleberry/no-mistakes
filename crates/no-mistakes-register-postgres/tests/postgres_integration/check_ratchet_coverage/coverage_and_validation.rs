use no_mistakes_core::check_ratchet::{profile_id, BaselineCoverage, BaselineEntry};
use no_mistakes_core::codebase::check_facts::CheckFactPlan;
use no_mistakes_core::codebase::postgres_analysis::identifier_plan::SqlIdentifierScan;
use no_mistakes_core::codebase::postgres_analysis::options::EmbeddedSqlOptions;
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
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

    let covered_advisory = BaselineEntry {
        kind: "advisory:postgres-no-offset".into(),
        analysis_profiles: BTreeSet::new(),
        ..low_entry.clone()
    };
    assert!(coverage.checked(&covered_advisory));
    assert!(!coverage.checked(&BaselineEntry {
        kind: "advisory:postgres-explicit-columns".into(),
        ..covered_advisory
    }));

    let mut invalid_config = config.clone();
    invalid_config.rules[0].exclude = vec!["[".into()];
    assert!(BaselineCoverage::planned(root, &invalid_config, &plan).is_err());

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
fn owner_profile_transfer_rejects_incomplete_non_owner_and_mismatched_profiles() {
    use no_mistakes_rule_kernel::check_ratchet::{BaselineSite, Coverage};
    let make_site = |profiles: &[&str]| BaselineSite {
        diagnostic_file: None,
        kind: "advisory:postgres-sql-shape-policy".into(),
        file: "lib/helper.ts".into(),
        line: Some(1),
        fingerprint: "a".repeat(32),
        legacy_fingerprints: Vec::new(),
        exemption: None,
        message: None,
        analysis_profiles: profiles.iter().map(|s| (*s).to_string()).collect(),
    };
    let owner_a = BTreeSet::from(["sql-advisory-owner:src/a.ts".to_string()]);
    assert!(!BaselineCoverage::Incomplete
        .can_transfer_owner_profile(&make_site(&["sql-advisory-owner:src/b.ts"]), &owner_a));

    let coverage = BaselineCoverage::planned(
        Path::new("/repo"),
        &NoMistakesConfig::default(),
        &CheckFactPlan::default(),
    )
    .unwrap();
    assert!(!coverage.can_transfer_owner_profile(&make_site(&[]), &owner_a));
    assert!(!coverage.can_transfer_owner_profile(&make_site(&["max:abc"]), &owner_a));
    assert!(!coverage.can_transfer_owner_profile(
        &make_site(&["sql-advisory-owner:src/b.ts"]),
        &BTreeSet::new(),
    ));
    assert!(!coverage.can_transfer_owner_profile(
        &make_site(&["sql-advisory-owner:src/b.ts"]),
        &BTreeSet::from(["required-predicate-owner:src/a.ts".to_string()]),
    ));
}

#[test]
fn live_catalog_mode_preserves_saved_json_catalog_allowances() {
    let root = Path::new("/repo");
    let config: NoMistakesConfig = serde_yaml::from_str(
        "rules:\n  - rule: postgres-required-comments\n    scope: repository\n    severity: advisory\n    options:\n      schemaCatalogPath: schema.json\n",
    )
    .unwrap();
    let entry = BaselineEntry {
        kind: "advisory:postgres-required-comments".into(),
        file: "schema.json".into(),
        fingerprint: "a".repeat(32),
        count: 1,
        analysis_profiles: BTreeSet::new(),
    };
    let offline_plan = CheckFactPlan {
        postgres_schema_catalog_paths: vec!["schema.json".into()],
        ..CheckFactPlan::default()
    };
    let mut offline = BaselineCoverage::planned(root, &config, &offline_plan).unwrap();
    assert!(offline.checked(&entry));

    offline.set_live_catalog(false);
    assert!(offline.checked(&entry));

    offline.set_live_catalog(true);
    assert!(!offline.checked(&entry));
}
