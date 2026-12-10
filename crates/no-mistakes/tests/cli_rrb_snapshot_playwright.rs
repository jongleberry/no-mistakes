use super::check_json_case::case;
use super::check_json_snapshot::{assert_saved_fixture, assert_saved_fixture_with_env_and_args};

type Case = (&'static str, std::path::PathBuf, std::path::PathBuf);

fn c(label: &'static str, dir: &str, config: &str) -> Case {
    case(label, &format!("test-cases/check-runner/{dir}"), config)
}

#[test]
fn playwright_coverage_json_matches_snapshot() {
    let dir = "playwright-coverage/fixture/effort-low";
    assert_saved_fixture(
        "playwright_coverage",
        &[
            c("default_max", dir, ".no-mistakes-default-max.yml"),
            c("report", dir, ".no-mistakes-report.yml"),
            c("advise", dir, ".no-mistakes-advise.yml"),
            c("ignore", dir, ".no-mistakes-ignore.yml"),
            c(
                "disable_file",
                "playwright-coverage/suppression",
                ".no-mistakes.yml",
            ),
        ],
    );
}

#[test]
fn playwright_prefer_test_id_locators_json_matches_snapshot() {
    assert_saved_fixture(
        "playwright_prefer_test_id_locators",
        &[
            c(
                "fail",
                "playwright-prefer-test-id-locators/fixture",
                ".no-mistakes.yml",
            ),
            c(
                "suppression",
                "playwright-prefer-test-id-locators/suppression",
                ".no-mistakes.yml",
            ),
        ],
    );
}

#[test]
fn playwright_unique_html_ids_json_matches_snapshot() {
    let dir = "playwright-unique-html-ids/fixture/effort-low";
    assert_saved_fixture(
        "playwright_unique_html_ids",
        &[
            c("default_max", dir, ".no-mistakes-default-max.yml"),
            c("report", dir, ".no-mistakes-report.yml"),
            c("advise", dir, ".no-mistakes-advise.yml"),
            c("ignore", dir, ".no-mistakes-ignore.yml"),
            c("mixed", dir, ".no-mistakes-mixed.yml"),
        ],
    );
}

#[test]
fn playwright_unique_test_ids_json_matches_snapshot() {
    let low = "playwright-unique-test-ids/fixture/effort-low";
    let owned = "playwright-unique-test-ids/fixture/html-id-ownership";
    assert_saved_fixture(
        "playwright_unique_test_ids",
        &[
            c("default_max", low, ".no-mistakes-default-max.yml"),
            c("report", low, ".no-mistakes-report.yml"),
            c("advise", low, ".no-mistakes-advise.yml"),
            c("ignore", low, ".no-mistakes-ignore.yml"),
            c("coverage_report", owned, "coverage-report.yml"),
            c("configured_report", owned, "configured-report.yml"),
            c("component_report", owned, "component-report.yml"),
            c("dedicated_html_report", owned, "dedicated-html-report.yml"),
            c(
                "disable_line",
                "playwright-unique-test-ids/suppression",
                ".no-mistakes.yml",
            ),
        ],
    );
}

#[test]
fn playwright_test_flow_json_matches_snapshot() {
    assert_saved_fixture_with_env_and_args(
        "playwright_test_flow",
        &[
            c(
                "batch_input",
                "playwright-test-flow/batch",
                ".no-mistakes.yml",
            ),
            c(
                "cross_file",
                "playwright-test-flow/fixture",
                ".no-mistakes.yml",
            ),
            c(
                "app_fanout_graph_only",
                "playwright-test-flow/fixture",
                ".no-mistakes-apps.yml",
            ),
            c(
                "per_project",
                "playwright-test-flow/fixture",
                ".no-mistakes-projects.yml",
            ),
            c(
                "missing_test_dir",
                "playwright-test-flow/fixture",
                ".no-mistakes-missing-test-dir.yml",
            ),
            c(
                "scoped_missing_test_dirs",
                "playwright-test-flow/fixture",
                ".no-mistakes-scoped-test-dirs.yml",
            ),
            c(
                "partial_prefix_missing_test_dirs",
                "playwright-test-flow/fixture",
                ".no-mistakes-prefix-test-dirs.yml",
            ),
            c(
                "brace_scoped_missing_test_dirs",
                "playwright-test-flow/fixture",
                ".no-mistakes-brace-test-dirs.yml",
            ),
            c(
                "project_scoped_missing_test_dirs",
                "playwright-test-flow/fixture",
                ".no-mistakes-project-scoped-test-dirs.yml",
            ),
            c(
                "explicit_empty_configs",
                "playwright-test-flow/fixture",
                ".no-mistakes-empty-configs.yml",
            ),
        ],
        &[],
        &["--include-suppressed"],
    );
}

#[test]
fn playwright_test_flow_stderr_keeps_incomplete_diagnostics_on_one_line() {
    let (_, root, config) = c("stderr", "playwright-test-flow/stderr", ".no-mistakes.yml");
    for format in ["json", "github", "human", "yml", "md", "paths"] {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["check", "--root"])
            .arg(&root)
            .arg("--config")
            .arg(&config)
            .args(["--format", format])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1), "{format}: {output:?}");
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(
            stderr.lines().any(|line| {
                line.starts_with("incomplete playwright-test-flow")
                    && line.contains(r"./missing\nfixture")
            }),
            "{format}: {stderr}"
        );
        if format == "json" {
            let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
            let message = report["incomplete"][0]["message"].as_str().unwrap();
            assert!(message.contains("./missing\nfixture"), "{report}");
        }
    }
}

#[test]
fn playwright_test_flow_escapes_findings_and_matcher_warnings_in_logs() {
    let (_, root, config) = c(
        "renderer",
        "playwright-test-flow/renderer",
        ".no-mistakes.yml",
    );
    for format in [None, Some("human"), Some("md"), Some("paths"), Some("json")] {
        let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
        command
            .args(["check", "--root"])
            .arg(&root)
            .arg("--config")
            .arg(&config);
        if let Some(format) = format {
            command.args(["--format", format]);
        }
        let output = command.output().unwrap();
        assert_eq!(output.status.code(), Some(1), "{format:?}: {output:?}");
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(
            stderr.lines().any(|line| {
                line.starts_with(r"playwright\u{2028}config.ts:")
                    && line.contains("Playwright testMatch cannot be fully analyzed")
            }),
            "{format:?}: {stderr}"
        );
        assert!(!stderr.contains('\u{2028}'), "{stderr}");
        let stdout = String::from_utf8(output.stdout).unwrap();
        if format == Some("json") {
            let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();
            assert_eq!(
                report["rules"][0]["file"],
                "e2e/sample\u{2028}record-##[sample].spec.ts"
            );
            assert!(
                report["warnings"][0]
                    .as_str()
                    .unwrap()
                    .starts_with("playwright\u{2028}config.ts:"),
                "{report}",
            );
        } else if format == Some("paths") {
            assert_eq!(
                stdout.lines().collect::<Vec<_>>(),
                [r"e2e/sample\u{2028}record-##[sample].spec.ts:4"]
            );
        } else if format.is_some() {
            assert!(!stdout.contains("##["), "{format:?}: {stdout}");
            assert!(
                stdout.contains(r"e2e/sample\u{2028}record-\u{23}#[sample].spec.ts"),
                "{format:?}: {stdout}"
            );
        }
    }
}

#[test]
fn playwright_test_flow_fixture_covers_paths_format_for_an_existing_rule() {
    let (_, root, config) = c(
        "renderer-existing-rule",
        "playwright-test-flow/renderer",
        ".no-mistakes-paths.yml",
    );
    for format in ["paths", "json"] {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["check", "--root"])
            .arg(&root)
            .arg("--config")
            .arg(&config)
            .args(["--format", format])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        let stdout = String::from_utf8(output.stdout).unwrap();
        if format == "paths" {
            assert_eq!(
                stdout.trim_end(),
                r"e2e/sample\u{2028}record-##[sample].spec.ts:1"
            );
        } else {
            let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();
            assert_eq!(report["rules"][0]["rule"], "banned-paths");
            assert_eq!(
                report["rules"][0]["file"],
                "e2e/sample\u{2028}record-##[sample].spec.ts"
            );
        }
    }
}
