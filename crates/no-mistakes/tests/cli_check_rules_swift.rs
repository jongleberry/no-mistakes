use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_no-mistakes"))
}

fn fixture(scenario: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/swift-no-raw-print/fixture")
            .join(scenario),
    )
}

fn config(rule: &str, name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules")
        .join(rule)
        .join("config")
        .join(name)
}

fn check(root: &Path, config: &Path) -> Output {
    Command::new(bin())
        .args(["check", "--root"])
        .arg(root)
        .arg("--config")
        .arg(config)
        .output()
        .unwrap()
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn swift_no_raw_print_cli_fails() {
    let root = fixture("fail");
    let out = check(
        &root,
        &config("swift-no-raw-print", "swift_no_raw_print_cli_fails.yml"),
    );
    assert!(!out.status.success(), "expected exit 1");
    assert!(
        stdout(&out).contains("swift-no-raw-print"),
        "{}",
        stdout(&out)
    );
    assert!(stdout(&out).contains("FeedView.swift"), "{}", stdout(&out));
}

#[test]
fn swift_no_raw_print_cli_passes() {
    let root = fixture("pass");
    let out = check(
        &root,
        &config("swift-no-raw-print", "swift_no_raw_print_cli_fails.yml"),
    );
    assert!(out.status.success(), "exit non-zero: {}", stdout(&out));
}

fn viewmodel_fixture(scenario: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/swift-viewmodel-main-actor/fixture")
            .join(scenario),
    )
}

#[test]
fn swift_viewmodel_main_actor_cli_fails() {
    let root = viewmodel_fixture("fail");
    let out = check(
        &root,
        &config(
            "swift-viewmodel-main-actor",
            "swift_viewmodel_main_actor_cli_fails.yml",
        ),
    );
    assert!(!out.status.success(), "expected exit 1");
    assert!(
        stdout(&out).contains("swift-viewmodel-main-actor"),
        "{}",
        stdout(&out)
    );
    assert!(
        stdout(&out).contains("BrokenViewModel.swift"),
        "{}",
        stdout(&out)
    );
}

#[test]
fn swift_viewmodel_main_actor_cli_passes() {
    let root = viewmodel_fixture("pass");
    let out = check(
        &root,
        &config(
            "swift-viewmodel-main-actor",
            "swift_viewmodel_main_actor_cli_fails.yml",
        ),
    );
    assert!(out.status.success(), "exit non-zero: {}", stdout(&out));
}

fn max_lines_fixture(scenario: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/swift-max-lines-per-file/fixture")
            .join(scenario),
    )
}

fn max_lines_config(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/swift-max-lines-per-file/configs")
        .join(name)
}

#[test]
fn swift_max_lines_per_file_cli_passes() {
    let root = max_lines_fixture("pass");
    let out = check(&root, &root.join(".no-mistakes.yml"));
    assert!(out.status.success(), "exit non-zero: {}", stdout(&out));
}

#[test]
fn swift_max_lines_per_file_cli_fails_and_respects_code_lines() {
    let root = max_lines_fixture("fail");
    let out = check(&root, &root.join(".no-mistakes.yml"));
    let text = stdout(&out);
    assert!(!out.status.success(), "expected exit 1");
    assert!(text.contains("swift-max-lines-per-file"), "{text}");
    assert!(text.contains("code lines"), "{text}");
    assert!(text.contains("OverLimit.swift"), "{text}");
    assert!(text.contains("MultilineString.swift"), "{text}");
    assert!(!text.contains("CommentsOnly.swift"), "{text}");
    assert!(!text.contains("ExactBoundary.swift"), "{text}");
    assert!(!text.contains("AllowedLegacy.swift"), "{text}");
    assert!(!text.contains("Generated/Schema.swift"), "{text}");
    assert!(!text.contains("OrderServiceTests.swift"), "{text}");
}

#[test]
fn swift_max_lines_per_file_cli_disabled_skips() {
    let root = max_lines_fixture("fail");
    let out = check(&root, &max_lines_config("disabled.yml"));
    assert!(
        out.status.success(),
        "disabled rule failed: {}",
        stdout(&out)
    );
}
