use super::*;
use std::path::PathBuf;

pub(super) fn fixture(name: &str) -> PathBuf {
    crate::test_support::rule_fixture_root(RULE_ID).join(name)
}

pub(super) fn config(name: &str) -> NoMistakesConfig {
    let path = crate::test_support::rule_fixture_root(RULE_ID)
        .parent()
        .unwrap()
        .join(format!("configs/{name}.yml"));
    serde_yaml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

pub(super) fn source(root: &str, relative: &str) -> String {
    std::fs::read_to_string(fixture(root).join(relative)).unwrap()
}

pub(super) fn rows(root: &str, name: &str) -> Vec<RuleFinding> {
    check(&fixture(root), &config(name)).unwrap()
}

pub(super) fn file_rows<'a>(findings: &'a [RuleFinding], suffix: &str) -> Vec<&'a RuleFinding> {
    findings
        .iter()
        .filter(|finding| match_file(&finding.file, suffix))
        .collect()
}

fn match_file(file: &str, suffix: &str) -> bool {
    if suffix.contains('/') {
        file.ends_with(suffix)
    } else {
        file.rsplit('/').next() == Some(suffix)
    }
}

pub(super) fn assert_needles(findings: &[RuleFinding], suffix: &str, needles: &[&str]) {
    let matched = file_rows(findings, suffix);
    assert_eq!(matched.len(), needles.len(), "{suffix}: {matched:?}");
    for needle in needles {
        assert!(
            matched
                .iter()
                .any(|finding| finding.message.contains(needle)),
            "{suffix} missing {needle}: {matched:?}"
        );
    }
}

pub(super) fn assert_silent(findings: &[RuleFinding], suffix: &str) {
    let matched = file_rows(findings, suffix);
    assert!(matched.is_empty(), "{suffix}: {matched:?}");
}

#[test]
fn hash_files_is_opt_in_and_restore_keys_can_be_allowed() {
    let denied = rows("hash-off", "hash-off");
    assert_needles(&denied, "hash-files.yml", &["allowHashFiles is false"]);
    assert_silent(&denied, "output.yml");
    assert!(rows("restore-ok", "restore-ok").is_empty());
}

#[test]
fn unreadable_workflow_bytes_are_reported() {
    let findings = rows("unreadable", "policy");
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].file, ".github/workflows/broken.yml");
    assert_eq!(findings[0].line, 2);
    assert!(findings[0].message.contains("UTF-8"));
}

#[test]
fn empty_cache_list_is_a_config_error() {
    let error = check(&fixture("policy"), &config("invalid"))
        .unwrap_err()
        .to_string();
    assert!(error.contains(RULE_ID), "{error}");
    assert!(error.contains("options.caches"), "{error}");
    assert!(
        error.contains("Expected a non-empty list of caches when forbiddenPaths is empty."),
        "{error}"
    );
}

#[test]
fn collect_config_errors_reports_filter_and_schema_errors() {
    let config: NoMistakesConfig = serde_yaml::from_str(
        r#"
rules:
  - rule: github-actions-cache-key-policy
    scope: repository
    include: ["[unclosed"]
    options:
      caches: true
"#,
    )
    .unwrap();
    let mut errors = Vec::new();
    let root = Path::new("/repo");
    super::collect_config_errors(root, None, &config, &mut errors);
    let config_path = root.join(".no-mistakes.yml");
    let mut with_location = Vec::new();
    super::collect_config_errors(root, Some(&config_path), &config, &mut with_location);
    assert_eq!(
        with_location,
        errors
            .iter()
            .map(|error| format!(".no-mistakes.yml: {error}"))
            .collect::<Vec<_>>()
    );
    let joined = errors.join("\n");
    assert!(joined.contains("[unclosed"), "{joined}");
    assert!(joined.contains("options.caches"), "{joined}");
}

#[test]
fn forbidden_paths_reports_workflows_and_composite_actions_and_respects_messages() {
    let default_findings = rows("forbidden-paths", "forbidden-paths");
    assert_eq!(default_findings.len(), 8, "{default_findings:?}");
    assert_needles(
        &default_findings,
        "cache.yml",
        &[
            "Caching `~/.local/share/example-store` is forbidden",
            "Caching `~/.local/share/example-store` is forbidden",
            "Caching `.cache/example-store` is forbidden",
            "Caching `~/.local/share/example-store` is forbidden",
        ],
    );
    assert_needles(
        &default_findings,
        "/store-cache/action.yml",
        &["Caching `~/.local/share/example-store` is forbidden"],
    );
    for file in [
        "unaligned-forbidden.yml",
        "aliased-path.yml",
        "aliased-store-cache/action.yml",
    ] {
        assert_needles(&default_findings, file, &["could not be aligned"]);
    }
    assert_silent(&default_findings, "aliased-other-path.yml");
    assert_silent(&default_findings, "node-store/action.yml");

    let custom_findings = rows("forbidden-paths", "forbidden-paths-custom-message");
    assert_eq!(custom_findings.len(), 8, "{custom_findings:?}");
    assert_eq!(
        custom_findings
            .iter()
            .filter(|finding| {
                finding.message == "Do not cache the example store; delete this cache step."
            })
            .count(),
        5,
        "{custom_findings:?}"
    );

    let rule_msg_findings = rows("forbidden-paths", "forbidden-paths-rule-message");
    assert_eq!(rule_msg_findings.len(), 8, "{rule_msg_findings:?}");
    assert_eq!(
        rule_msg_findings
            .iter()
            .filter(|finding| {
                finding.message == "Store caching is disabled in this repository; delete this step."
            })
            .count(),
        5,
        "{rule_msg_findings:?}"
    );

    let unset_findings = rows("forbidden-paths", "policy");
    assert!(unset_findings.is_empty(), "{unset_findings:?}");
}
