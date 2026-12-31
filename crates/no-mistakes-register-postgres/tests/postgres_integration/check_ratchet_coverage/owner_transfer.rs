use no_mistakes_core::check_ratchet::{
    BaselineCoverage, BaselineDocument, BaselineEntry, BaselineSite,
};
use no_mistakes_core::codebase::check_facts::CheckFactPlan;
use no_mistakes_core::codebase::postgres_analysis::identifier_plan::SqlIdentifierScan;
use no_mistakes_core::codebase::postgres_analysis::options::EmbeddedSqlOptions;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_invocation::RepoPath;
use no_mistakes_rule_kernel::check_ratchet::Coverage;
use std::collections::BTreeSet;
use std::path::Path;

#[test]
fn owner_profile_transfer_memoizes_and_seeds_owner_existence() {
    let fixture = RepoPath::resolve_native_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        Path::new(
            "../../test-cases/check-baseline/partial-coverage-preservation/imported-advisory-owner",
        ),
    );
    let config: NoMistakesConfig = serde_yaml::from_str(
        "rules:\n  - rule: postgres-sql-shape-policy\n    scope: repository\n    severity: advisory\n    include: ['src/*.ts']\n",
    )
    .unwrap();
    let mut plan = CheckFactPlan::default();
    plan.sql_identifier_profiles.insert(
        EmbeddedSqlOptions::default(),
        vec![SqlIdentifierScan::new(
            &fixture,
            &config,
            &config.rules[0],
            0,
            &["src/*.ts".to_string()],
            &[],
        )
        .unwrap()],
    );
    let make_site = |owner: &str| BaselineSite {
        diagnostic_file: None,
        kind: "advisory:postgres-sql-shape-policy".into(),
        file: "lib/helper.ts".into(),
        line: Some(1),
        fingerprint: "a".repeat(32),
        legacy_fingerprints: Vec::new(),
        exemption: None,
        message: None,
        analysis_profiles: BTreeSet::from([owner.to_string()]),
    };

    let missing_owner = BTreeSet::from(["sql-advisory-owner:src/removed.ts".to_string()]);
    let existing_owner = BTreeSet::from(["sql-advisory-owner:src/caller.ts".to_string()]);
    let site = make_site("sql-advisory-owner:src/renamed.ts");

    let coverage = BaselineCoverage::planned(&fixture, &config, &plan).unwrap();
    for _ in 0..4 {
        assert!(coverage.can_transfer_owner_profile(&site, &missing_owner));
        assert!(!coverage.can_transfer_owner_profile(&site, &existing_owner));
    }
    assert_eq!(coverage.owner_probe_count(), 2);

    let baseline = BaselineDocument {
        version: 1,
        entries: vec![
            BaselineEntry {
                kind: "advisory:postgres-sql-shape-policy".into(),
                file: "lib/helper.ts".into(),
                fingerprint: "a".repeat(32),
                count: 1,
                analysis_profiles: existing_owner.clone(),
            },
            BaselineEntry {
                kind: "advisory:postgres-sql-shape-policy".into(),
                file: "lib/helper.ts".into(),
                fingerprint: "b".repeat(32),
                count: 1,
                analysis_profiles: missing_owner.clone(),
            },
        ],
    };
    let mut seeded = BaselineCoverage::planned(&fixture, &config, &plan).unwrap();
    let caller = RepoPath::resolve_native_path(&fixture, Path::new("src/caller.ts"));
    seeded.seed_owner_existence(&[caller], Some(&baseline));
    assert_eq!(seeded.owner_probe_count(), 1);
    for _ in 0..4 {
        assert!(!seeded.can_transfer_owner_profile(&site, &existing_owner));
        assert!(seeded.can_transfer_owner_profile(&site, &missing_owner));
    }
    assert_eq!(seeded.owner_probe_count(), 1);
}
