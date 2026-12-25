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
fn malformed_and_opaque_shapes_report_unanalyzable_at_their_lines() {
    let root = rule_root().join("fixture/unanalyzable");
    for (name, expected) in [
        ("syntax-line.yml", vec![(1, "unanalyzable")]),
        ("non-mapping-root.yml", vec![(1, "unanalyzable")]),
        ("non-mapping-jobs.yml", vec![(3, "unanalyzable")]),
        ("non-sequence-steps.yml", vec![(6, "unanalyzable")]),
        (
            "run.yml",
            vec![
                (7, "unanalyzable"),
                (8, "unanalyzable"),
                (9, "unanalyzable"),
                (10, "unanalyzable"),
                (11, "unanalyzable"),
                (13, "unanalyzable"),
                (14, "unanalyzable"),
                (15, "unanalyzable"),
                (16, "unanalyzable"),
                (17, "accept"),
                (18, "--accept"),
                (19, "unanalyzable"),
                (22, "unanalyzable"),
                (23, "unanalyzable"),
                (25, "unanalyzable"),
                (26, "unanalyzable"),
                (27, "unanalyzable"),
                (28, "unanalyzable"),
                (29, "unanalyzable"),
                (30, "unanalyzable"),
                (31, "unanalyzable"),
                (32, "accept"),
                (32, "unanalyzable"),
                (39, "unanalyzable"),
                (40, "accept"),
                (49, "unanalyzable"),
            ],
        ),
        (
            "non-scalar.yml",
            vec![(9, "unanalyzable"), (12, "unanalyzable")],
        ),
        (
            "opaque.yml",
            vec![
                (2, "unanalyzable"),
                (4, "unanalyzable"),
                (7, "unanalyzable"),
                (8, "unanalyzable"),
            ],
        ),
        ("expression.yml", vec![(9, "unanalyzable")]),
        ("invalid.yml", vec![(1, "unanalyzable")]),
    ] {
        let rel = format!(".github/workflows/{name}");
        let found = findings(&root, &rel);
        let rows: Vec<_> = found
            .iter()
            .map(|finding| (finding.line, finding.target.as_deref().unwrap_or_default()))
            .collect();
        assert_eq!(rows, expected, "{name}: {found:?}");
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

#[test]
fn opaque_shell_scripts_report_unanalyzable() {
    let root = rule_root().join("fixture/opaque-shell-script");
    let found = findings(&root, ".github/workflows/check.yml");
    assert_eq!(
        found
            .iter()
            .map(|f| (f.line, f.target.as_deref()))
            .collect::<Vec<_>>(),
        [(7, Some("unanalyzable"))],
        "{found:?}"
    );
}

#[test]
fn heredoc_trailing_commands_time_subshells_and_backticks_report_findings() {
    let root = rule_root().join("fixture/heredoc-and-time");
    let bad = findings(&root, ".github/workflows/bad.yml");
    let rows: Vec<_> = bad
        .iter()
        .map(|f| (f.line, f.target.as_deref().unwrap_or_default()))
        .collect();
    assert_eq!(
        rows,
        [
            (8, "accept"),
            (13, "--accept"),
            (18, "unanalyzable"),
            (23, "unanalyzable"),
            (28, "accept"),
            (30, "accept"),
        ],
        "{bad:?}"
    );
    let clean = findings(&root, ".github/workflows/clean.yml");
    assert!(clean.is_empty(), "{clean:?}");
}

#[test]
fn redirects_process_subs_parameter_defaults_and_arithmetic_report_findings() {
    let root = rule_root().join("fixture/redirects-and-expansions");
    let bad = findings(&root, ".github/workflows/bad.yml");
    let rows: Vec<_> = bad
        .iter()
        .map(|f| (f.line, f.target.as_deref().unwrap_or_default()))
        .collect();
    assert_eq!(
        rows,
        [
            (8, "accept"),
            (11, "accept"),
            (14, "accept"),
            (17, "accept"),
            (20, "accept"),
            (22, "--accept"),
            (24, "accept"),
            (26, "accept"),
            (28, "accept"),
            (30, "accept"),
            (32, "unanalyzable"),
        ],
        "{bad:?}"
    );
    let clean = findings(&root, ".github/workflows/clean.yml");
    assert!(clean.is_empty(), "{clean:?}");
}
