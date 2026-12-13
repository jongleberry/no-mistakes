use super::*;
use crate::codebase::rules::test_correspondence::baseline_audit::{
    AuditPaths, EXISTING_SOURCE, MANIFEST, SOURCE_LOCATION, SUBJECT, TEST_LOCATION,
};
use crate::codebase::rules::test_correspondence::messages::{
    ClassifiedFinding, FindingKind, RoutedFindings,
};
use crate::codebase::ts_source::{FileInventory, SourceStore};
use crate::config::v2::{schema::unused_allow_policies::UnusedAllowPolicies, DisableDirectivePolicy};
use std::path::PathBuf;
use std::sync::Arc;

fn reworded_root() -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/test-correspondence/baseline-reworded"),
    )
}

#[test]
fn versioned_baseline_matches_after_finding_message_is_reworded() {
    let root = reworded_root();
    let baseline_path = root.join("baseline.json");
    let test_file = root.join("existing.test.ts");
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[
        baseline_path,
        test_file.clone(),
    ])));
    let mut audit = AuditPaths::default();
    audit
        .coverage
        .insert("existing.test.ts".to_owned(), TEST_LOCATION | EXISTING_SOURCE);
    let mut routed = RoutedFindings {
        findings: vec![ClassifiedFinding {
            kind: FindingKind::TestLocation,
            finding: RuleFinding {
                rule: super::super::RULE_ID.to_owned(),
                file: "existing.test.ts".to_owned(),
                line: 1,
                message: "existing.test.ts: completely reworded diagnostic text".to_owned(),
                import: None,
                target: None,
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
            },
        }],
        advisories: Vec::new(),
    };
    let mut baselines = Baselines::default();
    baselines
        .apply(
            &root,
            Some(&sources),
            ("baseline.json", DisableDirectivePolicy::Report),
            audit,
            &[test_file],
            &mut routed,
        )
        .unwrap();
    assert!(routed.findings.is_empty());
    assert!(routed.advisories.is_empty());
    let policies = UnusedAllowPolicies::default();
    assert!(baselines.unused(&policies).is_empty());
}

#[test]
fn versioned_baseline_does_not_match_different_kind_or_target() {
    let root = reworded_root();
    let baseline_path = root.join("baseline.json");
    let test_file = root.join("existing.test.ts");
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[
        baseline_path,
        test_file.clone(),
    ])));
    let mut audit = AuditPaths::default();
    audit.coverage.insert(
        "existing.test.ts".to_owned(),
        TEST_LOCATION | SUBJECT | EXISTING_SOURCE,
    );
    let mut routed = RoutedFindings {
        findings: vec![
            ClassifiedFinding {
                kind: FindingKind::TestSubject,
                finding: RuleFinding {
                    rule: super::super::RULE_ID.to_owned(),
                    file: "existing.test.ts".to_owned(),
                    line: 1,
                    message: "existing.test.ts: test must use its corresponding source module"
                        .to_owned(),
                    import: None,
                    target: None,
                    causes: Vec::new(),
                    uncovered_lines: Vec::new(),
                },
            },
            ClassifiedFinding {
                kind: FindingKind::TestLocation,
                finding: RuleFinding {
                    rule: super::super::RULE_ID.to_owned(),
                    file: "existing.test.ts".to_owned(),
                    line: 1,
                    message: "existing.test.ts: reworded".to_owned(),
                    import: None,
                    target: Some("existing.ts".to_owned()),
                    causes: Vec::new(),
                    uncovered_lines: Vec::new(),
                },
            },
        ],
        advisories: Vec::new(),
    };
    let mut baselines = Baselines::default();
    baselines
        .apply(
            &root,
            Some(&sources),
            ("baseline.json", DisableDirectivePolicy::Report),
            audit,
            &[test_file],
            &mut routed,
        )
        .unwrap();
    assert_eq!(routed.findings.len(), 2);
    let policies = UnusedAllowPolicies::default();
    let unused = baselines.unused(&policies);
    assert_eq!(unused.len(), 1);
    assert!(unused[0].message.contains("existing.test.ts: test-location"));
}

#[test]
fn finding_kind_coverage_bits_and_names_cover_every_variant() {
    for (kind, name, bit) in [
        (FindingKind::InlineSubject, "inline-subject", SUBJECT),
        (FindingKind::TestSubject, "test-subject", SUBJECT),
        (FindingKind::ForeignSubject, "foreign-subject", SUBJECT),
        (
            FindingKind::SubjectParseFailure,
            "subject-parse-failure",
            SUBJECT,
        ),
        (FindingKind::TestLocation, "test-location", TEST_LOCATION),
        (
            FindingKind::SourceLocation,
            "source-location",
            SOURCE_LOCATION,
        ),
        (
            FindingKind::ManifestParseFailure,
            "manifest-parse-failure",
            MANIFEST,
        ),
        (
            FindingKind::SourceParseFailure,
            "source-parse-failure",
            EXISTING_SOURCE,
        ),
    ] {
        assert_eq!(kind.as_str(), name);
        assert_eq!(kind.coverage_bit(), bit);
    }
}

#[test]
fn versioned_baseline_rejects_positional_array_entries() {
    let root = reworded_root();
    let baseline_path = root.join("positional-entry.json");
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[baseline_path])));
    let mut routed = RoutedFindings::default();
    let mut baselines = Baselines::default();
    let error = baselines
        .apply(
            &root,
            Some(&sources),
            ("positional-entry.json", DisableDirectivePolicy::Report),
            AuditPaths::default(),
            &[],
            &mut routed,
        )
        .unwrap_err();
    let message = format!("{error:#}");
    assert!(message.contains("row starts at line 4"), "{message}");
    assert!(message.contains("expected an object entry"), "{message}");
}
