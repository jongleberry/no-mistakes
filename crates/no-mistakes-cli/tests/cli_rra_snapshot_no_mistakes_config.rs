use super::check_json_snapshot::{assert_saved_fixture, rules_path};
use no_mistakes::codebase::rules::run_filesystem_rules_with_config;
use no_mistakes::config::v2::NoMistakesConfig;
use std::collections::BTreeMap;
use std::path::PathBuf;

const RULE: &str = "no-mistakes-config";
const INLINE_TESTS: &str = "rust-no-inline-tests";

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
                "bun_node",
                rules_path(RULE, "fixture", "bun-node"),
                rules_path(RULE, "fixture", "bun-node/.no-mistakes.yml"),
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
            (
                "check_routes_pass",
                rules_path(RULE, "fixture", "check-routes-pass"),
                rules_path(RULE, "fixture", "check-routes-pass/.no-mistakes.yml"),
            ),
            (
                "check_routes_fail",
                rules_path(RULE, "fixture", "check-routes-fail"),
                rules_path(RULE, "fixture", "check-routes-fail/.no-mistakes.yml"),
            ),
        ],
    );
}

#[test]
fn rust_source_rule_regressions_match_snapshot() {
    assert_saved_fixture(
        "rust_source_rule_regressions",
        &[("combined", rust_source_fixture(), PathBuf::new())],
    );
}

#[test]
fn rust_source_roots_validate_the_same_paths_the_rule_scans() {
    let root = rust_source_fixture();
    let yaml = std::fs::read_to_string(root.join(".no-mistakes.yml")).unwrap();
    let mut config: NoMistakesConfig = serde_yaml::from_str(&yaml).unwrap();
    config.rules.retain(|rule| {
        rule.rule == RULE || (rule.rule == INLINE_TESTS && rule.options.get("roots").is_none())
    });
    assert_eq!(config.rules.len(), 2);
    let files = [root.join("labels/lib.rs")];

    for (option_root, expected_rule) in [
        (root.join("labels"), INLINE_TESTS),
        (root.join("layout/../labels"), INLINE_TESTS),
        (root.join(".."), INLINE_TESTS),
        (root.join("../missing-labels"), RULE),
    ] {
        config.rules[1].options = no_mistakes_rule_kernel::config::rules::RuleOptions::new(
            BTreeMap::from([("roots", [&option_root])]),
        )
        .unwrap();
        let findings = run_filesystem_rules_with_config(&root, &config, &files).unwrap();
        assert_eq!(findings.len(), 1, "{option_root:?}: {findings:?}");
        assert_eq!(findings[0].rule, expected_rule, "{option_root:?}");
    }
}

fn rust_source_fixture() -> PathBuf {
    rules_path("filesystem-dispatch", "rust-source-regressions", "fixture")
}

#[test]
fn runner_glob_syntax_fails_without_opt_in_rules() {
    let root = rules_path(RULE, "fixture", "invalid-runner-glob");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--format", "json", "--lock-timeout", "0", "--root"])
        .arg(root)
        .output()
        .unwrap();
    let error = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{error}");
    assert!(output.stdout.is_empty());
    assert!(error.trim_end().ends_with(
        ".no-mistakes.yml:3: tests.jest.configs[0]: contains invalid glob `jest.config.[js`: unclosed character class; missing ']'. Fix the glob syntax or remove this entry."
    ), "{error}");
}

#[test]
fn runner_glob_preset_only_requires_literal_configs() {
    let root = rules_path(RULE, "fixture", "preset-runner-globs");
    assert_saved_fixture(
        "runner_glob_preset",
        &[("mixed_paths", root, PathBuf::new())],
    );
}

#[test]
fn test_pattern_warnings_precede_exclusions() {
    let root = rules_path(RULE, "fixture", "test-patterns");
    assert_saved_fixture("test_pattern_warnings", &[("mixed", root, PathBuf::new())]);
}
