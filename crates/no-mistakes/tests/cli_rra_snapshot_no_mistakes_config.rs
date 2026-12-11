use super::check_json_snapshot::{assert_saved_fixture, rules_path};
use std::path::PathBuf;

const RULE: &str = "no-mistakes-config";

#[test]
fn no_mistakes_config_json_matches_snapshot() {
    // The rule reports the loaded config. An outside --config path is absolute,
    // so only empty reports are snapshotted.
    let pass = rules_path(RULE, "fixture", "pass");
    assert_saved_fixture(
        "no_mistakes_config",
        &[
            (
                "pass",
                pass.clone(),
                rules_path(RULE, "configs", "pass.yml"),
            ),
            (
                "repo_root_dot",
                pass.clone(),
                rules_path(RULE, "configs", "repo-root-dot.yml"),
            ),
            (
                "env_all_limit",
                pass,
                rules_path(RULE, "configs", "env-all-limit.yml"),
            ),
            (
                "unmatched_dockerfile_glob",
                rules_path(RULE, "fixture", "missing-dockerfile-glob"),
                rules_path(RULE, "fixture", "missing-dockerfile-glob/.no-mistakes.yml"),
            ),
        ],
    );
}

#[test]
fn rust_source_rule_regressions_match_snapshot() {
    let root = rules_path("filesystem-dispatch", "rust-source-regressions", "fixture");
    assert_saved_fixture(
        "rust_source_rule_regressions",
        &[("combined", root, PathBuf::new())],
    );
}
