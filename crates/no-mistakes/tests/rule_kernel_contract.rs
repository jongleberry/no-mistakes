use no_mistakes::codebase::rules::{
    source_store_for_files, suppress_domain_findings_with_sources, FindingCause, RuleFinding,
    SuppressedFinding, SuppressionTarget,
};
use no_mistakes::config::v2::Unanalyzable;
use no_mistakes_rule_kernel::baseline::{read_baseline_file, BASELINE_VERSION};
use no_mistakes_rule_kernel::suppression::SuppressionDirectiveKind;
use serde_json::{json, Value};
use std::{path::Path, process::Command};

#[test]
fn source_store_and_reexports_bridge_rule_kernel_sources_and_suppression() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");

    // Type-identity checks across the re-export boundary.
    let finding = RuleFinding {
        rule: "my-rule".to_string(),
        file: "safe.ts".to_string(),
        line: 1,
        message: "example".to_string(),
        import: None,
        target: None,
        causes: vec![FindingCause {
            kind: "contract",
            file: "safe.ts".to_string(),
            line: Some(1),
            callee: None,
            detail: "checked".to_string(),
        }],
        uncovered_lines: Vec::new(),
    };
    let kernel_finding: no_mistakes_rule_kernel::finding::RuleFinding = finding.clone();
    let kernel_policy: no_mistakes_rule_kernel::file_diagnostics::Unanalyzable =
        Unanalyzable::Advise;
    assert_eq!(kernel_finding.rule, "my-rule");
    assert_eq!(
        kernel_policy,
        no_mistakes_rule_kernel::file_diagnostics::Unanalyzable::Advise
    );

    // SourceStore implements RuleSources for baseline loading.
    let baseline_path = repo_root.join("fixtures/metrics/complexity/baseline-valid.json");
    let baseline_store = source_store_for_files(&[baseline_path]);
    let baseline = read_baseline_file(
        &repo_root,
        "complexity",
        "fixtures/metrics/complexity/baseline-valid.json",
        &baseline_store,
    )
    .unwrap();
    assert_eq!(baseline.version, BASELINE_VERSION);
    assert_eq!(baseline.entries.len(), 1);
    assert_eq!(baseline.entries[0].symbol, "legacyDispatch");

    // SourceStore implements SuppressionSources for domain suppression accounting.
    let suppression_root = repo_root.join("fixtures/rules/suppression/repo-relative");
    let suppression_store = source_store_for_files(&[suppression_root.join("safe.ts")]);
    let mut findings = vec![finding];
    let suppressed: Vec<SuppressedFinding> = suppress_domain_findings_with_sources(
        &suppression_root,
        &mut findings,
        &suppression_store,
        |item| SuppressionTarget {
            domain: "rules",
            rule: &item.rule,
            file: &item.file,
            line: Some(item.line),
            reason: &item.message,
            identity: None,
        },
    );
    assert!(findings.is_empty());
    assert_eq!(suppressed.len(), 1);
    assert_eq!(suppressed[0].rule, "my-rule");
    assert_eq!(suppressed[0].directive.kind, SuppressionDirectiveKind::File);
}

#[test]
fn check_reports_stale_baseline_entries_from_complete_coverage() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-baseline/empty-discovery");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--format", "json", "--jobs", "1", "--root"])
        .arg(root)
        .output()
        .expect("run check");
    let report: Value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|error| panic!("{error}: {}", String::from_utf8_lossy(&output.stderr)));

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        report["baselineRatchet"],
        json!({
            "baselineFile": ".no-mistakes-baseline.json",
            "baselineUpdated": false,
            "counts": {
                "unanalyzable": {"new": 0, "baselined": 0, "exempted": 0, "stale": 1},
            },
            "new": [],
            "baselined": [],
            "exempted": [],
            "stale": [{
                "kind": "unanalyzable",
                "file": "src/deleted.ts",
                "fingerprint": "9a5833918cbaa487395202063f447fed",
                "count": 1,
            }],
        })
    );
}
