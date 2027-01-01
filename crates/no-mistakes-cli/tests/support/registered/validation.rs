use crate::codebase::rules::{validate_rule_options, validate_rule_options_for_session};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use crate::test_support::rule_fixture_root;
use std::collections::BTreeSet;
use std::path::Path;

#[test]
fn missing_location_falls_back_to_the_config_file() {
    let config = serde_yaml::from_str(
        &std::fs::read_to_string(
            rule_fixture_root("options-audit").join("issue-4110/invalid-options.yml"),
        )
        .unwrap(),
    )
    .unwrap();
    let error = validate_rule_options(
        Path::new("project"),
        Path::new("configs/fallback.yml"),
        &config,
        &|_| None,
    )
    .unwrap_err()
    .to_string();
    assert!(error.starts_with("configs/fallback.yml:1:"), "{error}");
    assert!(error.contains("options.bogusOption"), "{error}");
}

fn shrink_dir() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/github-actions-job-timeouts/allow-shrink")
}

fn shrink_config(name: &str) -> NoMistakesConfig {
    serde_yaml::from_str(&std::fs::read_to_string(shrink_dir().join(name)).unwrap()).unwrap()
}

fn shrink_repo() -> tempfile::TempDir {
    use crate::test_support::{git_commit_all, git_init, materialize_saved_fixture};

    let repo = materialize_saved_fixture(&shrink_dir());
    git_init(repo.path());
    git_commit_all(repo.path(), "base");
    repo
}

fn shrink_error(root: &Path, config: &NoMistakesConfig) -> String {
    format!(
        "{:#}",
        validate_rule_options(root, Path::new(".no-mistakes.yml"), config, &|_| None).unwrap_err()
    )
}

#[test]
fn allow_only_shrinks_without_a_base_requires_check_base() {
    let mut config = shrink_config("head-shrink.yml");
    config.allow_shrink_check = true;
    let message = shrink_error(&shrink_dir(), &config);
    assert!(message.contains("requires check --base"), "{message}");
}

#[test]
fn allow_only_shrinks_with_an_unknown_base_cannot_read_the_base_config() {
    let mut config = shrink_config("head-shrink.yml");
    config.allow_shrink_check = true;
    config.allow_shrink_base = Some("no-such-revision-for-allow-shrink".to_string());
    let message = shrink_error(shrink_repo().path(), &config);
    assert!(message.contains("cannot read the base config"), "{message}");
}

#[test]
fn allow_only_shrinks_requires_max_minutes() {
    let message = shrink_error(&shrink_dir(), &shrink_config("head-no-max.yml"));
    assert!(message.contains("requires maxMinutes"), "{message}");
}

#[test]
fn session_validation_falls_back_to_the_default_config_path() {
    let mut config = shrink_config("head-shrink.yml");
    config.allow_shrink_check = true;
    let session = crate::codebase::analysis_session::AnalysisSession::new(None);
    for config_path in [Some(Path::new("configs/ci.yml")), None] {
        let error =
            validate_rule_options_for_session(&session, &shrink_dir(), config_path, &config)
                .unwrap_err();
        let message = format!("{error:#}");
        assert!(message.contains("requires check --base"), "{message}");
    }
}

#[test]
fn every_registered_rule_is_accepted_or_rejected_for_entry_message() {
    use crate::codebase::rules::{entry_messages::EntryMessages, rule_ids::configurable_rule_ids};

    let registered: BTreeSet<_> = configurable_rule_ids().collect();
    assert!(!registered.is_empty());
    let mut config = NoMistakesConfig::default();
    for id in &registered {
        let entry: RuleDef = serde_yaml::from_str(&format!(
            "rule: {id}\nscope: repository\nmessage: Entry text\n"
        ))
        .unwrap();
        config.rules.push(entry);
    }
    let root = rule_fixture_root("options-audit").join("issue-4110");
    let stderr = validate_rule_options(&root, Path::new(".no-mistakes.yml"), &config, &|_| None)
        .unwrap_err()
        .to_string();
    let messages = EntryMessages::new(&root, &config).unwrap();
    for id in crate::codebase::rules::entry_messages::self_prefixed_rules() {
        assert!(
            registered.contains(id),
            "SELF_PREFIXED_RULES contains unknown rule `{id}`"
        );
    }
    let mut rejected = Vec::new();
    for id in registered {
        if stderr.contains(&format!("rule `{id}` does not support `message`")) {
            rejected.push(id);
            continue;
        }
        let mut text = "generated text".to_owned();
        messages.apply_unprefixed(id, "web/src/orders.ts", &mut text);
        assert_eq!(text, "Entry text: generated text", "{id}");
    }
    assert_eq!(
        rejected,
        [
            "assert-no-fetch",
            "http-call-static-paths",
            "http-route-static-paths",
            "queue-dashboard-reachability",
            "route-consistency",
        ]
    );
}

fn source_rule_errors(name: &str) -> String {
    let root = rule_fixture_root("options-audit").join("issue-4110");
    let config: NoMistakesConfig =
        serde_yaml::from_str(&std::fs::read_to_string(root.join(name)).unwrap()).unwrap();
    let docs =
        crate::codebase::rules::required_local_docs::check_required_doc_section(&root, &config)
            .unwrap_err();
    format!("{docs:#}")
}

#[test]
fn in_memory_source_rule_calls_report_invalid_options() {
    let docs = source_rule_errors("semantic-errors.yml");
    assert!(docs.contains("options.glob"), "{docs}");
}

#[test]
fn in_memory_source_rules_report_invalid_application_scope() {
    let docs = source_rule_errors("legacy-policies.yml");
    assert!(docs.contains("include contains invalid glob"), "{docs}");
}

#[test]
fn in_memory_source_rules_reject_malformed_option_types() {
    let docs = source_rule_errors("malformed-source-options.yml");
    assert!(docs.contains("at options.glob: invalid type"), "{docs}");
}
