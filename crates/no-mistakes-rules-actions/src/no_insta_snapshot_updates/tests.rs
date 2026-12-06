use super::{check_workflow, is_workflow_file, RULE_ID};
use std::path::{Path, PathBuf};

fn rule_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/github-actions-no-insta-snapshot-updates")
}

fn findings(root: &Path, rel: &str) -> Vec<no_mistakes_rule_kernel::finding::RuleFinding> {
    let source = std::fs::read_to_string(root.join(rel)).unwrap();
    let value = serde_yaml::from_str(&source).unwrap_or(serde_yaml::Value::Null);
    check_workflow(rel, &source, &value)
}

#[test]
fn reports_insta_update_env_and_accept_commands() {
    let root = rule_root().join("fixture/demo");
    let found = findings(&root, ".github/workflows/check.yml");
    assert!(found.iter().all(|f| f.rule == RULE_ID));
    let lines: Vec<_> = found.iter().map(|f| f.line).collect();
    assert_eq!(lines, [9], "{found:?}");
}

#[test]
fn ignores_composite_and_non_workflow_paths() {
    let root = rule_root().join("fixture/pass");
    assert!(is_workflow_file(".github/workflows/check.yml"));
    assert!(!is_workflow_file(".github/actions/example/action.yml"));
    let found = findings(&root, ".github/workflows/check.yml");
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn dynamic_commands_and_opaque_shapes_are_unanalyzable() {
    let root = rule_root().join("fixture/dynamic-commands");
    let found = findings(&root, ".github/workflows/check.yml");
    assert_eq!(
        found
            .iter()
            .map(|f| (f.line, f.target.as_deref()))
            .collect::<Vec<_>>(),
        [(7, Some("unanalyzable")), (9, Some("unanalyzable"))],
        "{found:?}"
    );
}

#[test]
fn env_policy_scopes_report_each_insta_update_value() {
    let root = rule_root().join("fixture/scopes");
    let found = findings(&root, ".github/workflows/check.yml");
    assert_eq!(
        found.iter().map(|f| f.line).collect::<Vec<_>>(),
        [4, 8, 12, 15, 21],
        "{found:?}"
    );
}

#[test]
fn malformed_yaml_paths_are_handled_without_panic() {
    let root = rule_root().join("fixture/unanalyzable");
    for rel in [
        ".github/workflows/syntax-line.yml",
        ".github/workflows/non-mapping-root.yml",
        ".github/workflows/non-mapping-jobs.yml",
        ".github/workflows/non-sequence-steps.yml",
        ".github/workflows/run.yml",
        ".github/workflows/non-scalar.yml",
        ".github/workflows/opaque.yml",
        ".github/workflows/expression.yml",
        ".github/workflows/invalid.yml",
    ] {
        let _ = findings(&root, rel);
    }
}

#[test]
fn merge_key_paths_report_unanalyzable() {
    let root = rule_root().join("fixture/merge-keys");
    let found = findings(&root, ".github/workflows/merge.yml");
    assert!(
        found
            .iter()
            .all(|f| f.target.as_deref() == Some("unanalyzable")),
        "{found:?}"
    );
    assert_eq!(found.iter().map(|f| f.line).collect::<Vec<_>>(), [3, 5, 9]);
}
