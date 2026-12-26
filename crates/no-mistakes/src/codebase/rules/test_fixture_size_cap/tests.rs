use super::RULE_ID;
use crate::codebase::ts_source::discover_files;
use crate::config::v2::load_v2_config;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::PathBuf;

fn saved(kind: &str, name: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/test-fixture-size-cap")
            .join(kind)
            .join(name),
    )
}

fn check_saved(root: &str, config: &str) -> anyhow::Result<Vec<RuleFinding>> {
    let root = saved("fixture", root);
    let config = load_v2_config(&root, Some(&saved("configs", config)))?;
    let files = discover_files(&root, &[]);
    super::check_with_files(&root, &config, &files)
}

fn sorted_messages(findings: &[RuleFinding]) -> Vec<&str> {
    let mut messages: Vec<_> = findings
        .iter()
        .map(|finding| finding.message.as_str())
        .collect();
    messages.sort_unstable();
    messages
}

const OVER_NEW: &str = "new Array length 10000 exceeds threshold 1000";

#[test]
fn saved_policy_reports_only_in_scope_literals() {
    let findings = check_saved("policy", "policy.yml").unwrap();
    assert_eq!(
        sorted_messages(&findings),
        [
            "Array.from length 1001 exceeds threshold 1000",
            "Array.from length 2000 exceeds threshold 1000",
            OVER_NEW,
        ]
    );
    assert!(findings.iter().all(|finding| finding.rule == RULE_ID));
    assert!(findings.iter().all(|finding| finding.line > 0));
    assert!(findings
        .iter()
        .all(|finding| !finding.file.contains("orders") && !finding.file.ends_with(".md")));
    assert!(check_saved("pass", "policy.yml").unwrap().is_empty());
    assert!(check_saved("policy", "no-threshold.yml")
        .unwrap()
        .is_empty());
    assert!(check_saved("policy", "empty-options.yml")
        .unwrap()
        .is_empty());
    assert!(check_saved("file-disabled", "policy.yml")
        .unwrap()
        .is_empty());
}

#[test]
fn configured_each_calls_message_and_suppression() {
    assert_eq!(
        sorted_messages(&check_saved("each", "each-calls.yml").unwrap()),
        ["test.each size 50000 exceeds threshold 1000"]
    );
    assert_eq!(
        sorted_messages(&check_saved("policy", "no-each.yml").unwrap()),
        [
            "Array.from length 1001 exceeds threshold 1000",
            "Array.from length 2000 exceeds threshold 1000",
            OVER_NEW,
        ]
    );
    assert_eq!(
        sorted_messages(&check_saved("message", "message.yml").unwrap()),
        ["widget fixtures: Array.from length 1001 exceeds threshold 1000"]
    );
    let root = saved("fixture", "suppressed");
    let config = load_v2_config(&root, Some(&saved("configs", "policy.yml"))).unwrap();
    let files = discover_files(&root, &[]);
    let sources = super::super::source_store_for_files(&files);
    let deferred =
        super::check_with_files_and_sources(&root, &config, &files, &sources, true, None).unwrap();
    let applied =
        super::check_with_files_and_sources(&root, &config, &files, &sources, false, None).unwrap();
    assert_eq!(deferred.len(), 3, "{deferred:?}");
    assert_eq!(
        sorted_messages(&applied),
        ["new Array length 9000 exceeds threshold 1000"]
    );
}

#[test]
fn saved_recall_reports_bare_array_and_literal_siblings() {
    assert_eq!(
        sorted_messages(&check_saved("recall", "it-each.yml").unwrap()),
        [
            "it.each size 10000 exceeds threshold 1000",
            "it.each size 10000 exceeds threshold 1000",
            "it.each size 10000 exceeds threshold 1000",
            "it.each size 10000 exceeds threshold 1000",
            "it.each size 10001 exceeds threshold 1000",
            "it.each size 10001 exceeds threshold 1000",
            OVER_NEW,
        ]
    );
}

#[test]
fn saved_boundary_tables_are_silent_until_each_calls_is_set() {
    assert!(check_saved("boundary", "policy.yml").unwrap().is_empty());
    assert_eq!(
        sorted_messages(&check_saved("boundary", "it-each.yml").unwrap()),
        [
            "it.each size 1001 exceeds threshold 1000",
            "it.each size 20261004 exceeds threshold 1000",
            "it.each size 30001 exceeds threshold 1000",
            "it.each size 3601 exceeds threshold 1000",
        ]
    );
}

#[test]
fn saved_dynamic_length_drops_a_length_a_later_form_can_replace() {
    assert_eq!(
        sorted_messages(&check_saved("dynamic-length", "policy.yml").unwrap()),
        [
            "Array.from length 5000 exceeds threshold 1000",
            "Array.from length 5000 exceeds threshold 1000",
            "Array.from length 5000 exceeds threshold 1000",
        ]
    );
}

#[test]
fn saved_configs_reject_bad_options_before_scanning() {
    let glob = check_saved("policy", "bad-glob.yml")
        .unwrap_err()
        .to_string();
    assert!(glob.contains("scopes.tests"), "{glob}");
    let each = check_saved("policy", "bad-each.yml")
        .unwrap_err()
        .to_string();
    assert!(each.contains("eachCalls"), "{each}");
    let threshold = check_saved("policy", "bad-threshold.yml")
        .unwrap_err()
        .to_string();
    assert!(threshold.contains("threshold"), "{threshold}");
    let mode = check_saved("policy", "bad-each-table-mode.yml")
        .unwrap_err()
        .to_string();
    assert!(mode.contains("options.eachTableMode"), "{mode}");
}
