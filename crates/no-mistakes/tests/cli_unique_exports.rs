use std::path::PathBuf;
use std::process::{Command, Output};

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_no-mistakes"))
}

fn fixture(name: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis")
            .join(name)
            .join("fixture"),
    )
}

fn run(args: &[&str]) -> Output {
    Command::new(bin())
        .args(args)
        .output()
        .expect("no-mistakes should run")
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("stdout should be utf8")
}

#[test]
fn global_check_scans_unique_exports_project_roots_outside_root() {
    let root = fixture("unique-exports-outside-root/app");
    let output = run(&["check", "--root", root.to_str().unwrap(), "--json"]);

    assert_eq!(output.status.code(), Some(1));
    let json: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let codebase = json["codebase"].as_array().unwrap();
    assert!(codebase
        .iter()
        .any(|finding| finding["exportName"] == "OutsideDuplicate"));
}

fn check_discovery_fixture(name: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/check-discovery")
            .join(name)
            .join("fixture"),
    )
}

/// A repository-relative path entry in `filesystem.skipDirectories` skips
/// exactly that directory: `unique-exports` keeps reporting elsewhere instead
/// of failing on missing facts, `complexity` leaves the skipped file out, and
/// neither `web/generated` nor `other/web/gen` is matched.
#[test]
fn check_skip_directories_path_entry_applies_to_fact_rules() {
    let root = check_discovery_fixture("skip-path-entries");
    let output = run(&["check", "--root", root.to_str().unwrap(), "--json"]);

    let json: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(
        !json
            .as_object()
            .is_some_and(|report| report.contains_key("incomplete")),
        "no missing-facts incomplete entries: {json}"
    );
    let codebase = json["codebase"].as_array().unwrap();
    assert!(codebase
        .iter()
        .any(|finding| finding["exportName"] == "total"));
    let mut complexity_files: Vec<&str> = json["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|finding| finding["file"].as_str())
        .collect();
    complexity_files.sort_unstable();
    assert_eq!(
        complexity_files,
        ["other/web/gen/c.ts", "web/generated/c.ts"]
    );
}

/// A file another rule reopens through `include` enters the shared inventory
/// without the facts `unique-exports` would have requested for it; the rule
/// must leave it out instead of failing the run.
#[test]
fn check_skip_directories_reopened_file_does_not_break_unique_exports() {
    let root = check_discovery_fixture("skip-path-entries");
    let config = root.join("reopen.yml");
    let output = run(&[
        "check",
        "--root",
        root.to_str().unwrap(),
        "--config",
        config.to_str().unwrap(),
        "--json",
    ]);

    let json: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(
        !json
            .as_object()
            .is_some_and(|report| report.contains_key("incomplete")),
        "no missing-facts incomplete entries: {json}"
    );
    let codebase = json["codebase"].as_array().unwrap();
    assert!(codebase
        .iter()
        .any(|finding| finding["exportName"] == "total"));
    // The reopening include still reports the file for the rule that reopens it.
    assert!(json["rules"]
        .as_array()
        .unwrap()
        .iter()
        .any(|finding| finding["file"] == "web/gen/c.ts" && finding["rule"] == "complexity"));
}
