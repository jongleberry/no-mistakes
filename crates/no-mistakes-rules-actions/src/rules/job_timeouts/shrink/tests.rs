use super::{base_map, findings};
use crate::rules::tests::{TestActionsHost, TestConfig};
use std::path::{Path, PathBuf};

fn saved(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/github-actions-job-timeouts/allow-shrink")
        .join(name)
        .canonicalize()
        .unwrap()
}

fn config(name: &str) -> TestConfig {
    serde_yaml::from_str(&std::fs::read_to_string(saved(name)).unwrap()).unwrap()
}

fn failure(name: &str, loaded: Option<PathBuf>, base: Option<&str>) -> String {
    let config = config(name);
    let root = saved(name).parent().unwrap().to_path_buf();
    let mut host = TestActionsHost::new(&root, &config);
    host.loaded_config_path = loaded;
    host.allow_shrink_base = base.map(str::to_string);
    format!("{:#}", findings(&host).unwrap_err())
}

#[test]
fn a_shrink_only_rule_without_a_loaded_config_path_fails() {
    let message = failure("head-shrink.yml", None, Some("HEAD"));
    assert!(
        message.contains("loaded config path is missing"),
        "{message}"
    );
}

#[test]
fn an_unreadable_loaded_config_fails() {
    let message = failure(
        "head-shrink.yml",
        Some(saved("tracked.txt").with_file_name("no-such-config.yml")),
        Some("HEAD"),
    );
    assert!(message.contains("cannot read"), "{message}");
}

#[test]
fn allow_entries_that_do_not_decode_fail() {
    let message = failure(
        "head-shrink.yml",
        Some(saved("head-bad-options.yml")),
        Some("HEAD"),
    );
    assert!(message.contains("cannot read allow entries"), "{message}");
}

#[test]
fn a_missing_base_ref_fails() {
    let message = failure("head-shrink.yml", Some(saved("head-shrink.yml")), None);
    assert!(message.contains("requires check --base"), "{message}");
}

#[test]
fn an_unknown_base_revision_fails() {
    let message = failure(
        "head-shrink.yml",
        Some(saved("head-shrink.yml")),
        Some("no-such-revision-for-allow-shrink"),
    );
    assert!(message.contains("cannot read the base config"), "{message}");
}

#[test]
fn an_absent_or_null_base_application_has_no_entries() {
    assert!(base_map(None).unwrap().is_empty());
    assert!(base_map(Some(&serde_yaml::Value::Null)).unwrap().is_empty());
}

#[test]
fn a_base_application_that_does_not_decode_fails() {
    let value = serde_yaml::Value::String("not-options".to_string());
    let message = format!("{:#}", base_map(Some(&value)).unwrap_err());
    assert!(
        message.contains("cannot read allow entries from the base config"),
        "{message}"
    );
}

#[test]
fn a_rule_that_does_not_opt_in_never_reads_the_loaded_config() {
    let fragment = saved("fragment-outside").join(".no-mistakes/rules/ci.yml");
    let config = config("base-empty.yml");
    let root = saved("base-empty.yml").parent().unwrap().to_path_buf();
    let mut host = TestActionsHost::new(&root, &config);
    host.loaded_config_path = Some(fragment);
    assert!(findings(&host).unwrap().is_empty());
}
