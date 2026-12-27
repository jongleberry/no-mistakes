use super::check_json_snapshot::{assert_saved_fixture, assert_saved_fixture_with_env, rules_path};
use std::path::PathBuf;

fn cfg(name: &str) -> PathBuf {
    rules_path("forbidden-lint-suppressions", "configs", name)
}

#[test]
fn forbidden_lint_suppressions_python_go_json_matches_snapshot() {
    let root = rules_path("forbidden-lint-suppressions", "python-go", ".");
    assert_saved_fixture_with_env(
        "forbidden_lint_suppressions_python_go",
        &[
            ("mixed", root.clone(), root.join(".no-mistakes.yml")),
            ("forms", root.clone(), root.join("forms.yml")),
            ("named", root.clone(), root.join("named.yml")),
            ("broken", root.clone(), root.join("broken.yml")),
            ("disabled", root.clone(), root.join("disabled.yml")),
        ],
        &[("PATH", "")],
    );
}

#[test]
fn forbidden_lint_suppressions_json_matches_snapshot() {
    let root = rules_path("forbidden-lint-suppressions", "fixture", ".");
    assert_saved_fixture(
        "forbidden_lint_suppressions",
        &[
            ("default", root.clone(), cfg("default.yml")),
            ("explicit", root.clone(), cfg("explicit.yml")),
            ("blanket", root.clone(), cfg("blanket.yml")),
            ("typescript", root.clone(), cfg("ts.yml")),
            ("no_directives", root.clone(), cfg("none.yml")),
            ("no_matches", root.clone(), cfg("no-matches.yml")),
            ("excluded", root.clone(), cfg("excluded.yml")),
            ("custom_message", root.clone(), cfg("custom.yml")),
            ("quoted", root.clone(), cfg("quoted.yml")),
            ("html_comments", root, cfg("html.yml")),
        ],
    );
}

#[test]
fn forbidden_lint_suppressions_native_json_matches_snapshot() {
    let root = rules_path("forbidden-lint-suppressions", "native", ".");
    assert_saved_fixture_with_env(
        "forbidden_lint_suppressions_native",
        &[
            ("default", root.clone(), root.join("default.yml")),
            ("aliases", root.clone(), root.join("aliases.yml")),
            ("pragma", root.clone(), root.join("pragma.yml")),
            ("blanket", root.clone(), root.join("blanket.yml")),
            ("overlap", root.clone(), root.join("overlap.yml")),
            (
                "explicit_csharp",
                root.clone(),
                root.join("explicit-csharp.yml"),
            ),
            (
                "explicit_swift",
                root.clone(),
                root.join("explicit-swift.yml"),
            ),
            ("swift_all_id", root.clone(), root.join("swift-all-id.yml")),
            ("broken", root.clone(), root.join("broken.yml")),
        ],
        &[("PATH", "")],
    );
}

#[test]
fn forbidden_lint_suppressions_csharp_suppress_args_json_matches_snapshot() {
    let root = rules_path("forbidden-lint-suppressions", "csharp-suppress-args", ".");
    assert_saved_fixture(
        "forbidden_lint_suppressions_csharp_suppress_args",
        &[("default", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn included_comments_json_matches_snapshot() {
    let root = rules_path("forbidden-lint-suppressions", "included", ".");
    assert_saved_fixture(
        "included_comments",
        &[
            ("explicit", root.clone(), root.join(".no-mistakes.yml")),
            ("project", root.clone(), root.join("project.yml")),
        ],
    );
}

#[test]
fn registry_literals_json_matches_snapshot() {
    let root = rules_path("finite-set-consistency", "registry", ".");
    assert_saved_fixture(
        "registry_literals",
        &[
            (
                "missing_and_stale",
                root.clone(),
                root.join(".no-mistakes.yml"),
            ),
            ("complete", root.clone(), root.join("pass.yml")),
            ("supplemental", root.clone(), root.join("supplemental.yml")),
            ("unsupported", root.clone(), root.join("computed.yml")),
            (
                "unsupported_types",
                root.clone(),
                root.join("unsupported.yml"),
            ),
            ("advisory", root.clone(), root.join("advise.yml")),
            ("missing_target", root.clone(), root.join("missing.yml")),
        ],
    );
}

#[test]
fn registry_literals_missing_file_stays_incomplete_under_advise() {
    let root = rules_path("finite-set-consistency", "registry", ".");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join("absent.yml"))
        .args(["--format", "json"])
        .output()
        .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(!output.status.success(), "{report}");
    assert!(
        report["incomplete"].as_array().is_some_and(|failures| {
            failures.iter().any(|failure| {
                failure["consumer"] == "finite-set-consistency"
                    && failure.to_string().contains("absent.ts")
            })
        }),
        "{report}"
    );
}

#[test]
fn forbidden_lint_suppressions_python_go_mixed_newlines() {
    let root = tempfile::tempdir().unwrap();
    let fixture = rules_path(
        "forbidden-lint-suppressions",
        "python-go",
        ".no-mistakes.yml",
    );
    std::fs::copy(fixture, root.path().join(".no-mistakes.yml")).unwrap();
    std::fs::write(
        root.path().join("sample.py"),
        "value = 1\r# ruff: noqa: F401\rimport os\r\nimport sys  # noqa: F401\n",
    )
    .unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(root.path())
        .args(["--format", "json"])
        .output()
        .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let lines: Vec<_> = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["line"].as_u64().unwrap())
        .collect();
    assert_eq!(lines, [2, 4], "{report}");
}
