use super::check_json_snapshot::{assert_saved_fixture, rules_path};
use std::process::Command;

const RULE: &str = "gh-api-argument-safety";

#[test]
fn gh_api_argument_safety_json_matches_snapshot() {
    let default = rules_path(RULE, "configs", "default.yml");
    let advise = rules_path(RULE, "configs", "advise.yml");
    let ignore = rules_path(RULE, "configs", "ignore.yml");
    assert_saved_fixture(
        "gh_api_argument_safety",
        &[
            (
                "ts-wrappers",
                rules_path(RULE, "fixture", "ts-wrappers"),
                default.clone(),
            ),
            (
                "shell-and-workflows",
                rules_path(RULE, "fixture", "shell-and-workflows"),
                default.clone(),
            ),
            ("clean", rules_path(RULE, "fixture", "clean"), default),
            (
                "shell-advise",
                rules_path(RULE, "fixture", "shell-and-workflows"),
                advise,
            ),
            (
                "ts-ignore",
                rules_path(RULE, "fixture", "ts-wrappers"),
                ignore,
            ),
        ],
    );
}

#[test]
fn gh_api_argument_safety_invalid_options_exit_2() {
    let root = rules_path(RULE, "fixture", "clean");
    for (config_name, expected) in [
        ("invalid-wrapper.yml", "argumentPosition"),
        ("invalid-shell-glob.yml", "shellFiles"),
    ] {
        let config = rules_path(RULE, "configs", config_name);
        let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["--lock-timeout", "0", "--jobs", "1", "check", "--root"])
            .arg(&root)
            .arg("--config")
            .arg(&config)
            .args(["--format", "json"])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2), "{config_name}");
        assert!(output.stdout.is_empty(), "stdout must be empty on exit 2");
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(stderr.contains(expected), "{config_name}: {stderr}");
    }
}
