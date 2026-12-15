use super::super::tests::{rule_fixture_root, TestActionsHost, TestConfig};
use super::check_with_files_and_sources_deferred;
use crate::job_timeouts::{compile_options, Options, RULE_ID};
use no_mistakes_rule_kernel::config::analysis_policy::Effort;
use no_mistakes_rule_kernel::config::rules::{RuleDef, RuleScope};
use no_mistakes_rule_kernel::paths::normalize_path;
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    normalize_path(&rule_fixture_root(RULE_ID).join(name))
}

#[test]
fn unreadable_workflow_is_skipped() {
    let root = fixture("pass");
    let path = root.join(".github/workflows/missing.yml");
    let cfg = TestConfig::default();
    let host = TestActionsHost::new(&root, &cfg);
    let opts = compile_options(Options::default(), None);
    assert!(super::check_file(&host, &path, &opts, false).is_empty());
}

#[test]
fn unsupported_partner_option_is_rejected_at_decode() {
    let root = fixture("effort-policy");
    let cfg = |name: &str| -> TestConfig {
        serde_yaml::from_str(&std::fs::read_to_string(root.join(name)).unwrap()).unwrap()
    };
    let job_err = cfg("ignored-exclude.yml")
        .rules
        .iter()
        .find(|r| r.rule == "github-actions-job-timeouts")
        .unwrap()
        .strict_rule_options::<Options>()
        .err()
        .unwrap()
        .to_string();
    assert!(job_err.contains("options.exclude"), "{job_err}");

    let Err(err) = cfg("unknown.yml")
        .rules
        .iter()
        .find(|r| r.rule == "github-actions-step-timeouts")
        .unwrap()
        .strict_rule_options::<crate::step_timeouts::Options>()
    else {
        panic!("expected strict option error for unknown.yml");
    };
    assert!(err.to_string().contains("options.unsupported"), "{err}");
}

#[test]
fn deferred_suppression_preserves_used_findings_without_inventing_stale_findings() {
    for (name, expected) in [("deferred-used", 1), ("deferred-stale", 0)] {
        let root = fixture(name);
        let files = vec![root.join(".github/workflows/ci.yml")];
        let cfg = TestConfig {
            rules: vec![RuleDef {
                rule: RULE_ID.into(),
                scope: Some(RuleScope::Repository),
                ..Default::default()
            }],
            ..Default::default()
        };
        let host = TestActionsHost::new(&root, &cfg);
        assert!(check_with_files_and_sources_deferred(&host, &files, false)
            .unwrap()
            .is_empty());
        let raw = check_with_files_and_sources_deferred(&host, &files, true).unwrap();
        assert_eq!(raw.len(), expected, "{name}: {raw:?}");
    }
}

#[test]
fn certified_low_effort_uses_partner_max_minutes_cap() {
    let root = fixture("effort-policy");
    let mut cfg: TestConfig =
        serde_yaml::from_str(&std::fs::read_to_string(root.join("low.yml")).unwrap()).unwrap();
    cfg.effort = Some(Effort::Low);
    let files = ["ci", "other"]
        .map(|name| root.join(format!(".github/workflows/{name}.yml")))
        .to_vec();
    let host = TestActionsHost::new(&root, &cfg);
    let findings = check_with_files_and_sources_deferred(&host, &files, false).unwrap();
    assert!(!findings.iter().any(|f| f.message.contains("step \"over\"")));
    assert!(findings
        .iter()
        .any(|f| f.message.contains("step timeout sum")));
}
