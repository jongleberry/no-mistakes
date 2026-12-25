use super::super::tests::{rule_fixture_root, TestActionsHost, TestConfig};
use super::diagnostics_with_files_and_sources;
use crate::no_insta_snapshot_updates::RULE_ID;
use no_mistakes_rule_kernel::config::analysis_policy::Unanalyzable;
use std::path::PathBuf;

fn config(name: &str) -> TestConfig {
    let fixture = rule_fixture_root(RULE_ID);
    let config_path = fixture.parent().unwrap().join("configs").join(name);
    serde_yaml::from_str(&std::fs::read_to_string(config_path).unwrap()).unwrap()
}

#[test]
fn check_with_files_applies_inline_and_file_suppressions() {
    let fixture = rule_fixture_root(RULE_ID);
    let root = fixture.join("suppression");
    let cfg = config("enabled.yml");
    let files: Vec<PathBuf> = [
        root.join(".github/workflows/check.yml"),
        root.join(".github/workflows/regenerate.yml"),
    ]
    .into_iter()
    .collect();
    let host = TestActionsHost::new(&root, &cfg);
    let findings = diagnostics_with_files_and_sources(&host, &files, false)
        .unwrap()
        .findings;
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].file, ".github/workflows/check.yml");
    assert_eq!(findings[0].line, 16);
}

#[test]
fn missing_workflow_reports_read_failure_through_unanalyzable_policy() {
    let root = rule_fixture_root(RULE_ID).join("demo");
    let missing = [root.join(".github/workflows/missing.yml")];
    let cfg = config("enabled.yml");
    let mut host = TestActionsHost::new(&root, &cfg);
    for (policy, failures, advisories) in [
        (Unanalyzable::Report, 1, 0),
        (Unanalyzable::Advise, 0, 1),
        (Unanalyzable::Ignore, 0, 0),
    ] {
        host.config.unanalyzable = Some(policy);
        let out = diagnostics_with_files_and_sources(&host, &missing, false).unwrap();
        assert_eq!(
            (out.findings.len(), out.advisories.len()),
            (failures, advisories)
        );
        for diagnostic in out.findings.iter().chain(&out.advisories) {
            assert_eq!(diagnostic.line, 1);
            assert_eq!(diagnostic.target.as_deref(), Some("unanalyzable"));
            assert!(diagnostic.message.contains("cannot read source"));
        }
    }
    assert_eq!(host.physical_read_count(), 1);
}

#[test]
fn invalid_utf8_workflow_reports_byte_line_and_honors_file_suppression() {
    let root = rule_fixture_root(RULE_ID).join("unreadable");
    let files = [
        root.join(".github/workflows/invalid-utf8.yml"),
        root.join(".github/workflows/suppressed.yml"),
    ];
    let cfg = config("enabled.yml");
    let host = TestActionsHost::new(&root, &cfg);
    let out = diagnostics_with_files_and_sources(&host, &files, false).unwrap();
    assert!(out.findings.is_empty(), "{:?}", out.findings);
    assert_eq!(out.advisories.len(), 1, "{:?}", out.advisories);
    assert_eq!(out.advisories[0].file, ".github/workflows/invalid-utf8.yml");
    assert_eq!(out.advisories[0].line, 2);
    assert_eq!(out.advisories[0].target.as_deref(), Some("unanalyzable"));
    assert_eq!(host.physical_read_count(), 2);

    let report_cfg = config("unanalyzable-report.yml");
    let report_host = TestActionsHost::new(&root, &report_cfg);
    let reported = diagnostics_with_files_and_sources(&report_host, &files, false).unwrap();
    assert_eq!(reported.findings.len(), 1, "{:?}", reported.findings);
    assert!(reported.advisories.is_empty());
    assert_eq!(report_host.physical_read_count(), 2);
}

#[test]
fn parse_error_uses_real_line_and_custom_message_comes_first() {
    let root = rule_fixture_root(RULE_ID).join("unanalyzable");
    let files = [root.join(".github/workflows/syntax-line.yml")];
    let cfg = config("custom-message.yml");
    let host = TestActionsHost::new(&root, &cfg);
    let out = diagnostics_with_files_and_sources(&host, &files, false).unwrap();
    assert!(out.findings.is_empty(), "{:?}", out.findings);
    assert_eq!(out.advisories.len(), 1, "{:?}", out.advisories);
    assert_eq!(out.advisories[0].line, 5);
    let text = out.advisories[0]
        .message
        .strip_prefix("Custom snapshot update policy message. ");
    assert!(text.is_some_and(|text| !text.is_empty()));
}
