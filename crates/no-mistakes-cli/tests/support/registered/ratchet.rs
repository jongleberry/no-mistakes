use crate::codebase::check_facts::CheckFactPlan;
use crate::config::v2::NoMistakesConfig;
use no_mistakes::check_ratchet::{BaselineCoverage, BaselineEntry};
use std::collections::BTreeSet;
use std::path::Path;
#[test]
fn runner_policy_exclude_paths_omits_excluded_workflows_from_ratchet_coverage() {
    let root = Path::new("/repo");
    let config: NoMistakesConfig = serde_yaml::from_str(
        "rules:\n  - rule: github-actions-runner-policy\n    scope: repository\n    options:\n      excludePaths:\n        - .github/workflows/ignored.yml\n",
    )
    .unwrap();
    let mut coverage = BaselineCoverage::planned(root, &config, &CheckFactPlan::default()).unwrap();
    let entry = |file: &str| BaselineEntry {
        kind: "advisory:github-actions-runner-policy".into(),
        file: file.into(),
        fingerprint: "0".repeat(32),
        count: 1,
        analysis_profiles: BTreeSet::new(),
    };
    assert!(coverage.checked_for_test(&entry(".github/workflows/ci.yml")));
    assert!(!coverage.checked_for_test(&entry(".github/workflows")));
    coverage.set_runner_directory_covered(true);
    assert!(coverage.checked_for_test(&entry(".github/workflows")));
    assert!(!coverage.checked_for_test(&entry(".github/workflows/ignored.yml")));
    assert!(!coverage.checked_for_test(&entry(".github/actions/local/action.yml")));

    let mut skipped = config.clone();
    skipped.filesystem.skip_directories = vec![".github".into()];
    let mut skipped_coverage =
        BaselineCoverage::planned(root, &skipped, &CheckFactPlan::default()).unwrap();
    skipped_coverage.set_runner_directory_covered(true);
    assert!(!skipped_coverage.checked_for_test(&entry(".github/workflows/ci.yml")));
    assert!(!skipped_coverage.checked_for_test(&entry(".github/workflows")));

    let session = crate::codebase::analysis_session::AnalysisSession::new(None);
    let directives =
        crate::codebase::rules::disable_directive_audit::PreparedDisableDirectives::prepare(
            root,
            &config,
            &[],
            &crate::codebase::ts_source::SourceStore::new(std::sync::Arc::new(
                crate::codebase::ts_source::FileInventory::from_paths(&[]),
            )),
        )
        .unwrap();
    let observed_false = BaselineCoverage::planned(root, &config, &CheckFactPlan::default())
        .unwrap()
        .observed_for_test(&config, &session, &directives)
        .unwrap();
    assert!(!observed_false.checked_for_test(&entry(".github/workflows")));

    session.record_runner_bare_required_covered(true);
    let observed_true = BaselineCoverage::planned(root, &config, &CheckFactPlan::default())
        .unwrap()
        .observed_for_test(&config, &session, &directives)
        .unwrap();
    assert!(observed_true.checked_for_test(&entry(".github/workflows")));
}

use crate::codebase::ts_source::VisiblePathSnapshot;
use std::path::PathBuf;
#[test]
fn suppressed_runner_advisory_keeps_ratchet_provenance_under_severity_error() {
    use no_mistakes::check_ratchet::advisories::{self, SqlFingerprints};
    use no_mistakes::codebase::rules::github_actions_runner_policy;
    use no_mistakes::config::v2::NoMistakesConfig;

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/github-actions-runner-policy/fixture/advisory-ratchet");
    let config: NoMistakesConfig = serde_yaml::from_str(
        "baselineRatchet: .no-mistakes-baseline.json\nrules:\n  - rule: github-actions-runner-policy\n    scope: repository\n    severity: error\n    options:\n      unanalyzable: advise\n      allowedLabels:\n        - ubuntu-latest\n",
    )
    .unwrap();
    let workflow = root.join(".github/workflows/ci.yml");
    let snapshot = VisiblePathSnapshot::new(&root);
    let sources = snapshot.source_store_for(&root);
    let report = github_actions_runner_policy::diagnostics_with_files_and_sources(
        &root,
        &config,
        std::slice::from_ref(&workflow),
        &sources,
        true,
    )
    .unwrap();
    assert!(report.findings.is_empty());
    assert!(report.advisories.is_empty());
    assert_eq!(report.suppressed.len(), 2);

    let mut advisories = report.advisories;
    let suppressed = crate::check_runner::results::suppression::test_support::account_for_test(
        &root,
        &sources,
        report.suppressed,
        &mut advisories,
    );
    let sites = advisories::sites(
        &root,
        &sources,
        &Default::default(),
        &config,
        &[],
        &suppressed,
        &mut SqlFingerprints::default(),
    );
    assert_eq!(sites.len(), 2);
    assert!(sites
        .iter()
        .all(|site| site.kind == "advisory:github-actions-runner-policy"));
    assert_eq!(sites[0].exemption, None);
    assert_eq!(
        sites[1].exemption.as_deref(),
        Some("-- Reviewed missing runs-on")
    );
}
