#[path = "../../../../../no-mistakes-cli/tests/common/allow_shrink_repo.rs"]
mod allow_shrink_repo;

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

fn failure(base: Option<&str>) -> String {
    let config = config("head-shrink.yml");
    let repo = allow_shrink_repo::committed_configs(&["base-shrink.yml"]);
    let mut host = TestActionsHost::new(repo.path(), &config);
    host.loaded_config_path = Some(repo.path().join(".no-mistakes.yml"));
    host.allow_shrink_base = base.map(str::to_string);
    format!("{:#}", findings(&host).unwrap_err())
}

#[test]
fn a_missing_base_ref_fails() {
    let message = failure(None);
    assert!(message.contains("requires check --base"), "{message}");
}

#[test]
fn an_unknown_base_revision_fails() {
    let message = failure(Some("no-such-revision-for-allow-shrink"));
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
fn a_rule_that_does_not_opt_in_never_reads_the_base() {
    let config = config("base-empty.yml");
    let root = saved("base-empty.yml").parent().unwrap().to_path_buf();
    let host = TestActionsHost::new(&root, &config);
    assert!(findings(&host).unwrap().is_empty());
}
