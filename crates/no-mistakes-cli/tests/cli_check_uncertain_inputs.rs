//! What a check cannot judge follows `unanalyzable`; every fixture except `nextjs-redirect-destinations/uncertain/delegated` keeps a control finding.

use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};
use std::path::PathBuf;

const POLICIES: [&str; 3] = ["report", "advise", "ignore"];

fn assert_policies(
    rule: &str,
    snapshot: &str,
    fixture: &str,
    configs: &str,
    expect_advisories: bool,
) {
    let root = rules_path(rule, "uncertain", fixture);
    let cases: Vec<(&str, PathBuf, PathBuf)> = POLICIES
        .iter()
        .map(|policy| {
            let config = rules_path(rule, "uncertain", configs).join(format!("{policy}.yml"));
            (*policy, root.clone(), config)
        })
        .collect();
    let report = assert_saved_fixture_report(snapshot, &cases, &[], &[]);
    if expect_advisories {
        assert!(
            report["advise"]["report"]["advisories"]
                .as_array()
                .is_some_and(|advisories| !advisories.is_empty()),
            "{snapshot}: `advise` must report at least one advisory: {}",
            report["advise"]["report"]
        );
    }
}

#[test]
fn declared_payload_unsupported_schema_follows_the_policy() {
    let rule = "declared-payload-compatibility";
    assert_policies(rule, "uncertain_declared_payload", "policy", "policy", true);
}

#[test]
fn forbidden_calls_unknown_call_follows_the_policy() {
    let rule = "forbidden-calls";
    assert_policies(rule, "uncertain_forbidden_calls", "policy", "policy", true);
}

#[test]
fn workflow_topology_malformed_workflow_follows_the_policy() {
    let rule = "workflow-topology-policy";
    assert_policies(
        rule,
        "uncertain_workflow_topology",
        "policy",
        "policy",
        true,
    );
}

#[test]
fn nextjs_incomplete_extraction_follows_the_policy_at_max_effort() {
    let rule = "nextjs-redirect-destinations";
    assert_policies(rule, "uncertain_nextjs_incomplete", "incomplete", ".", true);
    assert_policies(rule, "uncertain_nextjs_delegated", "delegated", ".", true);
}

/// A disable comment in an unjudged file is not unused; one in a finished file is.
#[test]
fn a_disable_comment_in_an_unjudged_file_is_not_reported_as_unused() {
    let rule = "postgres-sql-fragment-escape";
    assert_policies(
        rule,
        "uncertain_sql_fragment_disabled",
        "disabled",
        "disabled",
        false,
    );
    let rule = "workflow-topology-policy";
    assert_policies(
        rule,
        "uncertain_workflow_disabled",
        "disabled",
        "disabled",
        false,
    );
}

#[test]
fn sql_fragment_escape_gap_follows_the_policy() {
    let rule = "postgres-sql-fragment-escape";
    assert_policies(
        rule,
        "uncertain_sql_fragment_escape",
        "policy",
        "policy",
        true,
    );
}
