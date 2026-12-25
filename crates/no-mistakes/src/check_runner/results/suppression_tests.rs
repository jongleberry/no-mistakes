use super::suppression::suppress_react;
use no_mistakes::codebase::ts_source::VisiblePathSnapshot;
use no_mistakes::react_traits::Violation;
use std::path::PathBuf;

#[test]
fn line_less_react_findings_are_not_dropped_by_suppression_adapter() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/suppression-react-multiple");
    let snapshot = VisiblePathSnapshot::new(&root);
    let sources = snapshot.source_store_for(&root);
    let mut findings = vec![Violation {
        component: "Fetcher".to_string(),
        file: "app/Fetcher.tsx".to_string(),
        rule: "assert-no-fetch".to_string(),
        fetch: None,
        detail: None,
    }];
    let mut suppressed = Vec::new();
    suppress_react(&root, &sources, &mut findings, &[], &mut suppressed);
    assert_eq!(findings.len(), 1);
    assert!(suppressed.is_empty());
}

#[test]
fn aggregate_react_suppression_uses_sidecar_locations_for_public_four_field_findings() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/suppression-react-multiple");
    let snapshot = VisiblePathSnapshot::new(&root);
    let sources = snapshot.source_store_for(&root);
    let mut findings = vec![Violation {
        component: "Fetcher".to_string(),
        file: "app/Fetcher.tsx".to_string(),
        rule: "assert-no-fetch".to_string(),
        fetch: None,
        detail: None,
    }];
    let targets = vec![vec![no_mistakes::react_traits::ReactSuppressionTarget {
        file: "app/Fetcher.tsx".to_string(),
        line: 5,
    }]];
    let mut suppressed = Vec::new();
    suppress_react(&root, &sources, &mut findings, &targets, &mut suppressed);
    assert!(findings.is_empty());
    assert_eq!(suppressed.len(), 1);
    assert_eq!(suppressed[0].directive.line, 4);
}

#[test]
fn retained_react_finding_does_not_describe_a_suppressed_first_fetch() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/suppression-react-multiple");
    let snapshot = VisiblePathSnapshot::new(&root);
    let sources = snapshot.source_store_for(&root);
    let mut findings = vec![Violation {
        component: "Fetcher".to_string(),
        file: "app/Fetcher.tsx".to_string(),
        rule: "assert-no-fetch".to_string(),
        fetch: None,
        detail: Some("GET /api/first".to_string()),
    }];
    let targets = vec![vec![
        no_mistakes::react_traits::ReactSuppressionTarget {
            file: "app/Fetcher.tsx".to_string(),
            line: 5,
        },
        no_mistakes::react_traits::ReactSuppressionTarget {
            file: "app/Child.tsx".to_string(),
            line: 2,
        },
    ]];
    let mut suppressed = Vec::new();

    suppress_react(&root, &sources, &mut findings, &targets, &mut suppressed);

    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].detail, None);
    assert!(suppressed.is_empty());
}

#[test]
fn queue_suppression_retains_native_advisory_status_for_the_ratchet() {
    use super::suppression::{apply_if_requested, Inputs};
    use no_mistakes::check_ratchet::advisories::{self, SqlFingerprints};
    use no_mistakes::queue::{CheckFinding, CheckSeverity};

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-baseline/queue-suppression");
    let snapshot = VisiblePathSnapshot::new(&root);
    let sources = snapshot.source_store_for(&root);
    let queue_finding = |line, severity, message: &str| CheckFinding {
        kind: "fixture".into(),
        file: "usage.ts".into(),
        line,
        queue_file: None,
        queue_name: None,
        job: None,
        message: message.into(),
        severity,
    };
    let mut queues = vec![
        queue_finding(2, Some(CheckSeverity::Advisory), "bare advisory"),
        queue_finding(2, None, "failing queue finding"),
        queue_finding(4, Some(CheckSeverity::Advisory), "reasoned advisory"),
    ];
    let accounting = apply_if_requested(
        true,
        Inputs {
            pre_suppressed: Vec::new(),
            root: &root,
            sources: &sources,
            react: &mut Vec::new(),
            react_suppression_targets: None,
            queues: &mut queues,
            rules: &mut Vec::new(),
            rule_suppression_sources: &[],
            filesystem: &mut Vec::new(),
            integration: &mut Vec::new(),
            codebase: &mut Vec::new(),
            advisories: &mut Vec::new(),
        },
    );
    assert!(queues.is_empty());
    assert_eq!(accounting.suppressed.len(), 3);
    let sites = advisories::sites(
        &root,
        &sources,
        &Default::default(),
        &Default::default(),
        &[],
        &accounting.suppressed,
        &mut SqlFingerprints::default(),
    );
    assert_eq!(sites.len(), 2);
    assert_eq!(sites[0].kind, "advisory:queues-check");
    assert_eq!(sites[0].message.as_deref(), Some("bare advisory"));
    assert_eq!(sites[0].exemption, None);
    assert_eq!(
        sites[1].exemption.as_deref(),
        Some("Legacy queue records are reviewed.")
    );
}

#[test]
fn suppressed_runner_advisory_keeps_ratchet_provenance_under_severity_error() {
    use super::suppression::{apply_if_requested, Inputs};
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
    let accounting = apply_if_requested(
        true,
        Inputs {
            pre_suppressed: report.suppressed,
            root: &root,
            sources: &sources,
            react: &mut Vec::new(),
            react_suppression_targets: None,
            queues: &mut Vec::new(),
            rules: &mut Vec::new(),
            rule_suppression_sources: &[],
            filesystem: &mut Vec::new(),
            integration: &mut Vec::new(),
            codebase: &mut Vec::new(),
            advisories: &mut advisories,
        },
    );
    let sites = advisories::sites(
        &root,
        &sources,
        &Default::default(),
        &config,
        &[],
        &accounting.suppressed,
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
