use super::super::tests::{rule_fixture_root, TestActionsHost, TestConfig};
use super::*;
use no_mistakes_rule_kernel::config::analysis_policy::{
    EffectiveRuleAnalysis, Effort, Unanalyzable,
};
use no_mistakes_rule_kernel::config::rules::{RuleDef, RuleScope};
use no_mistakes_rule_kernel::paths::normalize_path;
use std::path::PathBuf;

const WORKFLOW: &str = ".github/workflows/ci.yml";

fn fixture_root(name: &str) -> PathBuf {
    normalize_path(&rule_fixture_root(RULE_ID).join(name))
}

fn rule(effort: Effort, unanalyzable: Unanalyzable) -> RuleDef {
    RuleDef {
        rule: RULE_ID.to_string(),
        scope: Some(RuleScope::Repository),
        resolved_analysis: Some(EffectiveRuleAnalysis {
            effort,
            unanalyzable,
        }),
        ..RuleDef::default()
    }
}

#[test]
fn applications_keep_independent_max_report_and_advise_policies() {
    let root = fixture_root("fail");
    let files = vec![root.join(WORKFLOW)];
    let config = TestConfig {
        rules: vec![
            rule(Effort::Low, Unanalyzable::Report),
            rule(Effort::Low, Unanalyzable::Advise),
            rule(Effort::Max, Unanalyzable::Ignore),
        ],
        ..Default::default()
    };
    let host = TestActionsHost::new(&root, &config);
    let result = diagnostics_with_files_and_sources(&host, &files, true).unwrap();
    assert_eq!(result.advisories.len(), 5);
    assert_eq!(
        result
            .findings
            .iter()
            .filter(|finding| finding.message.contains("unanalyzable at effort low"))
            .count(),
        5
    );
    assert!(result.findings.iter().any(|finding| finding
        .message
        .contains("downloads `https://example.invalid/b.tgz`")));
}

#[test]
fn shared_analysis_options_are_sanitized_but_unknown_rule_options_still_fail() {
    let root = fixture_root("fail");
    let files = vec![root.join(WORKFLOW)];
    let mut application = rule(Effort::Low, Unanalyzable::Advise);
    application.options = serde_yaml::from_str("effort: low\nunanalyzable: advise\n").unwrap();
    let mut config = TestConfig {
        rules: vec![application],
        ..Default::default()
    };
    let host = TestActionsHost::new(&root, &config);
    let result = diagnostics_with_files_and_sources(&host, &files, true).unwrap();
    assert_eq!(result.advisories.len(), 5);
    config.rules[0].options = serde_yaml::from_str("unexpected: true\n").unwrap();
    let host = TestActionsHost::new(&root, &config);
    let Err(error) = diagnostics_with_files_and_sources(&host, &files, true) else {
        panic!("expected invalid options error");
    };
    assert!(error.to_string().contains("invalid options"), "{error}");
}

#[test]
fn low_reports_unreadable_selected_workflow() {
    let root = fixture_root("effort-argv");
    let files = vec![root.join(".github/workflows/removed-after-discovery.yml")];
    assert!(!files[0].exists());
    let config = TestConfig {
        rules: vec![rule(Effort::Low, Unanalyzable::Report)],
        ..Default::default()
    };
    let host = TestActionsHost::new(&root, &config);
    let result = diagnostics_with_files_and_sources(&host, &files, false).unwrap();
    assert_eq!(result.findings.len(), 1);
    assert_eq!(
        result.findings[0].file,
        ".github/workflows/removed-after-discovery.yml"
    );
    assert_eq!(result.findings[0].target.as_deref(), Some("unanalyzable"));
    assert!(result.advisories.is_empty());
}
