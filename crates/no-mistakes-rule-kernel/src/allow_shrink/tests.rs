#[path = "../../../no-mistakes/tests/common/allow_shrink_repo.rs"]
mod allow_shrink_repo;

use super::{
    enabled_rule_options, numeric_allow_shrink_violations, read_config_at_merge_base,
    AllowShrinkViolation,
};
use std::collections::BTreeMap;
use std::path::Path;

fn map(entries: &[(&str, Option<u64>)]) -> BTreeMap<String, Option<u64>> {
    entries
        .iter()
        .map(|(key, max)| ((*key).to_string(), *max))
        .collect()
}

#[test]
fn reports_a_raised_entry_and_a_new_entry_above_the_default() {
    let violations = numeric_allow_shrink_violations(
        &map(&[("a.yml#x", Some(20))]),
        &map(&[("a.yml#x", Some(25)), ("b.yml#y", Some(12))]),
        10,
    );
    assert_eq!(
        violations,
        vec![
            AllowShrinkViolation::Raised {
                key: "a.yml#x".to_string(),
                from: Some(20),
                to: Some(25),
            },
            AllowShrinkViolation::NewAboveDefault {
                key: "b.yml#y".to_string(),
                to: Some(12),
                default_max: 10,
            },
        ]
    );
}

#[test]
fn lowering_removing_and_new_entries_within_the_default_pass() {
    let base = map(&[("a.yml#x", Some(25)), ("c.yml#z", Some(20))]);
    let head = map(&[("a.yml#x", Some(20)), ("d.yml#w", Some(10))]);
    assert!(numeric_allow_shrink_violations(&base, &head, 10).is_empty());
}

#[test]
fn an_exemption_is_above_a_numeric_ceiling() {
    let violations = numeric_allow_shrink_violations(
        &map(&[("a.yml#x", Some(20))]),
        &map(&[("a.yml#x", None), ("b.yml#y", None)]),
        10,
    );
    assert_eq!(violations.len(), 2);
    assert!(matches!(
        &violations[0],
        AllowShrinkViolation::Raised { to: None, .. }
    ));
    assert!(matches!(
        &violations[1],
        AllowShrinkViolation::NewAboveDefault { to: None, .. }
    ));
}

#[test]
fn commented_jsonc_keeps_enabled_applications_in_document_order() {
    let document = r#"{
      // timeout policy
      "rules": [
        {"rule": "other", "options": {"maxMinutes": 1}},
        {
          "rule": "github-actions-job-timeouts",
          "enabled": false,
          "options": {"maxMinutes": 30}
        },
        {
          "rule": "github-actions-job-timeouts",
          "options": {"allowOnlyShrinks": true, "maxMinutes": 10,}
        }
      ]
    }"#;
    let options = enabled_rule_options(
        document,
        Path::new(".no-mistakes.jsonc"),
        "github-actions-job-timeouts",
    )
    .unwrap();
    assert_eq!(options.len(), 1);
    assert_eq!(
        options[0]["allowOnlyShrinks"],
        serde_yaml::Value::Bool(true)
    );
}

#[test]
fn replacing_an_exemption_with_a_ceiling_is_a_shrink() {
    let violations = numeric_allow_shrink_violations(
        &map(&[("a.yml#x", None)]),
        &map(&[("a.yml#x", Some(30))]),
        10,
    );
    assert!(violations.is_empty());
}

const RULE: &str = "github-actions-job-timeouts";

fn read_error(config: &Path, base: &str) -> String {
    let repo = allow_shrink_repo::committed_configs(&["base-shrink.yml"]);
    format!(
        "{:#}",
        read_config_at_merge_base(repo.path(), config, base).unwrap_err()
    )
}

#[test]
fn a_base_that_is_empty_or_not_a_revision_is_rejected() {
    let repo = allow_shrink_repo::committed_configs(&["base-shrink.yml"]);
    for base in ["", "  ", "--upload-pack=x", "main branch"] {
        let error = read_config_at_merge_base(repo.path(), Path::new(".no-mistakes.yml"), base)
            .unwrap_err();
        let message = format!("{error:#}");
        assert!(message.contains("allow-list comparison base"), "{message}");
    }
}

#[test]
fn an_unknown_revision_fails_instead_of_skipping_the_comparison() {
    let message = read_error(
        Path::new(".no-mistakes.yml"),
        "no-such-revision-for-allow-shrink",
    );
    assert!(message.contains("resolve merge base"), "{message}");
}

#[test]
fn a_config_outside_the_worktree_is_an_error() {
    let message = read_error(&std::env::temp_dir(), "HEAD");
    assert!(message.contains("outside the Git worktree"), "{message}");
}

#[test]
fn the_worktree_root_is_not_a_config_path() {
    let message = read_error(Path::new("."), "HEAD");
    assert!(message.contains("cannot be read from Git"), "{message}");
}

#[test]
fn a_missing_config_is_an_error() {
    let message = read_error(Path::new("no-such-config.yml"), "HEAD");
    assert!(message.contains("read config"), "{message}");
}

#[test]
fn a_committed_config_is_read_at_the_merge_base() {
    let repo = allow_shrink_repo::committed_configs(&["base-shrink.yml"]);
    let document =
        read_config_at_merge_base(repo.path(), Path::new(".no-mistakes.yml"), "HEAD").unwrap();
    assert!(document.contains(RULE), "{document}");
}

#[test]
fn a_document_that_does_not_parse_is_an_error_not_an_empty_list() {
    for path in [
        ".no-mistakes.yml",
        ".no-mistakes.json",
        ".no-mistakes.jsonc",
    ] {
        let error = enabled_rule_options("rules: [", Path::new(path), RULE).unwrap_err();
        assert!(
            format!("{error:#}").contains("parse config while comparing allow lists"),
            "{path}: {error:#}"
        );
    }
}

#[test]
fn json_documents_keep_enabled_applications() {
    let document =
        r#"{"rules": [{"rule": "github-actions-job-timeouts", "options": {"maxMinutes": 10}}]}"#;
    let options = enabled_rule_options(document, Path::new(".no-mistakes.json"), RULE).unwrap();
    assert_eq!(options.len(), 1);
}

#[test]
fn follows_only_in_tree_config_links_at_the_base() {
    use super::git::git;
    let repo = allow_shrink_repo::committed_configs(&["base-shrink.yml"]);
    let root = repo.path();
    let run = |args: &[&str]| git(root, args).unwrap();
    run(&["mv", ".no-mistakes.yml", "config.yml"]);
    let link = |name: &str, path: &str| {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/github-actions-job-timeouts/allow-shrink")
            .join(name);
        let oid = run(&["hash-object", "-w", fixture.to_str().unwrap()]);
        run(&[
            "update-index",
            "--add",
            "--cacheinfo",
            "120000",
            oid.trim(),
            path,
        ]);
    };
    let commit = || {
        run(&[
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "-qm",
            "links",
        ])
    };
    link("root.link", ".no-mistakes.yml");
    link("fragment.link", ".no-mistakes/rules/app.yml");
    commit();
    let files = super::read_base_files(root, "HEAD", None).unwrap();
    assert_eq!(files.len(), 2);
    assert!(files.iter().all(|file| file.source.contains(RULE)));
    link("outside.link", ".no-mistakes.yml");
    commit();
    assert!(super::read_base_files(root, "HEAD", None).is_err());
}
