#[path = "cli_rrb_snapshot_tests/bun.rs"]
mod bun;
#[path = "cli_rrb_snapshot_tests/duplicate_body_baseline.rs"]
mod duplicate_body_baseline;
#[path = "cli_rrb_snapshot_tests/duplicate_body_output.rs"]
mod duplicate_body_output;
#[path = "cli_rrb_snapshot_tests/duplicate_body_review.rs"]
mod duplicate_body_review;
#[path = "cli_rrb_snapshot_tests/integration_test_no_mocks.rs"]
mod integration_test_no_mocks;
#[path = "cli_rrb_snapshot_tests/vitest_ci_path_callers.rs"]
mod vitest_ci_path_callers;
use super::check_json_case::case;
use super::check_json_snapshot::{assert_saved_fixture, assert_saved_fixture_report};

type Case = (&'static str, std::path::PathBuf, std::path::PathBuf);

fn c(label: &'static str, dir: &str, config: &str) -> Case {
    case(label, &format!("test-cases/rules/{dir}"), config)
}

fn correspondence(label: &'static str, scenario: &str) -> Case {
    let dir = format!("vitest-test-correspondence/fixture/{scenario}");
    c(label, &dir, ".no-mistakes.yml")
}

#[test]
fn test_email_domain_policy_json_matches_snapshot() {
    let email = |label, dir: &str| {
        c(
            label,
            &format!("test-email-domain-policy/{dir}"),
            ".no-mistakes.yml",
        )
    };
    assert_saved_fixture(
        "test_email_domain_policy",
        &[
            email("fail", "fixture"),
            email("suppressions", "suppressions"),
            email("urls", "unit-fixture/urls"),
        ],
    );
}

#[test]
fn test_no_duplicate_bodies_json_matches_snapshot() {
    let reports = assert_saved_fixture_report(
        "test_no_duplicate_bodies",
        &[c(
            "configured",
            "test-no-duplicate-bodies/fixture",
            ".no-mistakes.yml",
        )],
        &[],
        &["--include-suppressed"],
    );
    let result = &reports["configured"];
    assert_eq!(result["exitCode"], 1);
    let findings = result["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 3, "{result}");
}

#[test]
fn test_no_duplicate_bodies_reuses_runner_helpers_and_matches_callback_forms() {
    let reports = assert_saved_fixture_report(
        "test_no_duplicate_bodies_runner",
        &[c(
            "runner",
            "test-no-duplicate-bodies/runner",
            ".no-mistakes.yml",
        )],
        &[],
        &["--include-suppressed"],
    );
    let report = &reports["runner"]["report"];
    assert!(report["incomplete"].is_null(), "{report}");
    assert_eq!(report["rules"].as_array().unwrap().len(), 4, "{report}");
}

#[test]
fn test_no_duplicate_bodies_standalone_and_partial_sources() {
    use no_mistakes::codebase::rules::test_no_duplicate_bodies;
    use no_mistakes::config::v2::load_v2_config;

    let (_, root, _) = c(
        "configured",
        "test-no-duplicate-bodies/fixture",
        ".no-mistakes.yml",
    );
    let files = ["first.test.ts", "second.test.ts", "control.ts"].map(|file| root.join(file));
    let config = load_v2_config(&root, None).unwrap();
    let findings = test_no_duplicate_bodies::check_with_files(&root, &config, &files).unwrap();
    assert_eq!(findings.len(), 3, "{findings:?}");
    assert!(findings
        .iter()
        .all(|finding| !finding.message.contains("control.ts")));

    let error = load_v2_config(&root, Some(&root.join("without-include.yml"))).unwrap_err();
    assert!(
        error.to_string().contains("requires a rule-level include"),
        "{error:#}"
    );

    let partial = c(
        "partial",
        "test-no-duplicate-bodies/partial",
        ".no-mistakes.yml",
    );
    let (_, root, _) = &partial;
    let config = load_v2_config(root, None).unwrap();
    let error =
        test_no_duplicate_bodies::check_with_files(root, &config, &[root.join("broken.test.ts")])
            .unwrap_err();
    let failure = error
        .downcast_ref::<no_mistakes::codebase::check_outcome::CheckInputFailure>()
        .unwrap();
    assert_eq!(
        failure.file.as_deref(),
        Some(std::path::Path::new("broken.test.ts"))
    );
    let reports =
        assert_saved_fixture_report("test_no_duplicate_bodies_partial", &[partial], &[], &[]);
    let report = &reports["partial"]["report"];
    assert_eq!(report["rules"].as_array().unwrap().len(), 1, "{report}");
    let failures = report["incomplete"].as_array().unwrap();
    assert_eq!(failures.len(), 1, "{report}");
    assert_eq!(failures[0]["consumer"], test_no_duplicate_bodies::RULE_ID);
    assert_eq!(failures[0]["file"], "broken.test.ts");
}

#[test]
fn test_no_duplicate_bodies_reports_javascript_line_terminators() {
    let reports = assert_saved_fixture_report(
        "test_no_duplicate_bodies_line_endings",
        &[c(
            "mixed",
            "test-no-duplicate-bodies/line-endings",
            ".no-mistakes.yml",
        )],
        &[],
        &["--include-suppressed"],
    );
    let report = &reports["mixed"]["report"];
    let findings = report["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 2, "{report}");
    let duplicate = findings
        .iter()
        .find(|finding| finding["rule"] == "test-no-duplicate-bodies")
        .unwrap();
    assert_eq!(duplicate["line"], 2);
    assert!(duplicate["message"]
        .as_str()
        .unwrap()
        .contains("mixed.test.js:5"));
    let email = findings
        .iter()
        .find(|finding| finding["rule"] == "test-email-domain-policy")
        .unwrap();
    assert_eq!(email["import"], "unexpected@example.com");
    let suppressed = report["suppressed"].as_array().unwrap();
    assert_eq!(suppressed.len(), 2, "{report}");
    assert!(suppressed.iter().all(|finding| finding["line"] == 4));
    assert!(
        report["advisories"].as_array().unwrap().is_empty(),
        "{report}"
    );
}

#[test]
fn test_no_duplicate_bodies_escapes_incomplete_stderr() {
    let (_, root, config) = c(
        "stderr",
        "test-no-duplicate-bodies/stderr",
        ".no-mistakes.yml",
    );
    let output = duplicate_bodies_cli(&root, &config, "json");
    let stderr = String::from_utf8(output.stderr).unwrap();
    let diagnostics = stderr
        .lines()
        .filter(|line| line.starts_with("incomplete "))
        .collect::<Vec<_>>();
    assert_eq!(diagnostics.len(), 1, "{stderr}");
    assert!(
        diagnostics[0].contains(r"bad\u{2028}name.test.ts"),
        "{stderr}"
    );
    assert!(!stderr.contains('\u{2028}'), "{stderr}");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["incomplete"][0]["file"], "bad\u{2028}name.test.ts");
}

#[test]
fn test_no_duplicate_bodies_renders_titles_literally_in_markdown() {
    let (_, root, config) = c(
        "runner",
        "test-no-duplicate-bodies/runner",
        "markdown-baseline.yml",
    );
    let output = duplicate_bodies_cli(&root, &config, "md");
    assert_eq!(output.status.code(), Some(1));
    let markdown = String::from_utf8(output.stdout).unwrap();
    let baseline = markdown
        .lines()
        .find(|line| {
            line.starts_with("New ")
                && line.contains("test-no-duplicate-bodies")
                && line.contains("example")
        })
        .unwrap_or_else(|| panic!("{markdown}"));
    for escaped_title in [
        r"\[open\]\(https\://example\.com\)",
        r"\!\[status\]\(https\://example\.com/status\.png\)",
    ] {
        assert!(baseline.contains(escaped_title), "{baseline}");
        assert!(
            markdown
                .lines()
                .any(|line| line.starts_with("- ") && line.contains(escaped_title)),
            "{markdown}"
        );
    }
}

fn duplicate_bodies_cli(
    root: &std::path::Path,
    config: &std::path::Path,
    format: &str,
) -> std::process::Output {
    std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--format", format, "--root"])
        .arg(root)
        .arg("--config")
        .arg(config)
        .output()
        .unwrap()
}

#[test]
fn test_no_duplicate_bodies_compares_configured_sibling_projects() {
    let (_, root, config) = c(
        "sibling",
        "test-no-duplicate-bodies/review/sibling/request",
        ".no-mistakes.yml",
    );
    let output = duplicate_bodies_cli(&root, &config, "json");
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(report["incomplete"].is_null(), "{report}");
    let findings = report["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{report}");
    let message = findings[0]["message"].as_str().unwrap();
    assert!(message.contains("first external case") && message.contains("second external case"));
}

#[test]
fn test_no_duplicate_bodies_reviews_comments_modifiers_and_audit() {
    assert_saved_fixture_report(
        "test_no_duplicate_bodies_review",
        &[
            c(
                "comments",
                "test-no-duplicate-bodies/review/comments",
                ".no-mistakes.yml",
            ),
            c(
                "node",
                "test-no-duplicate-bodies/review/node",
                ".no-mistakes.yml",
            ),
            c(
                "audit",
                "test-no-duplicate-bodies/review/audit",
                ".no-mistakes.yml",
            ),
        ],
        &[],
        &["--include-suppressed"],
    );
}

#[test]
fn test_no_duplicate_bodies_escapes_human_and_path_records() {
    let (_, root, config) = c(
        "output",
        "test-no-duplicate-bodies/review/output",
        ".no-mistakes.yml",
    );
    for config in [config, root.join("baseline.yml")] {
        for (format, records) in [("human", 2), ("paths", 1)] {
            let output = duplicate_bodies_cli(&root, &config, format);
            assert_eq!(output.status.code(), Some(1), "{output:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            assert!(
                !stdout.contains("##[") && !stdout.contains('\u{2028}'),
                "{stdout}"
            );
            let locations = stdout
                .lines()
                .filter(|line| line.contains(r"label\u{2028}\u{23}#[example].test.js:1"))
                .count();
            let expected = if config.ends_with("baseline.yml") {
                records
            } else {
                1
            };
            assert_eq!(locations, expected, "{stdout}");
        }
    }
}

#[test]
fn test_no_dependency_pins_json_matches_snapshot() {
    let pins = |label| {
        c(
            label,
            &format!("test-no-dependency-pins/fixture/{label}"),
            ".no-mistakes.yml",
        )
    };
    assert_saved_fixture(
        "test_no_dependency_pins",
        &[pins("comments"), pins("fail"), pins("pass")],
    );
}

#[test]
fn test_no_dependency_pins_regex_check_json_snapshot() {
    let directory = "test-no-dependency-pins/fixture/regex-action-refs";
    let report = super::check_json_snapshot::assert_saved_fixture_report(
        "test_no_dependency_pins_regex",
        &[
            c(
                "defaults",
                &format!("{directory}/defaults"),
                ".no-mistakes.yml",
            ),
            c("custom", &format!("{directory}/custom"), ".no-mistakes.yml"),
            c("non_js", &format!("{directory}/text"), ".no-mistakes.yml"),
        ],
        &[],
        &[],
    );
    let findings = report["defaults"]["report"]["rules"].as_array().unwrap();
    let mut sites = findings
        .iter()
        .map(|finding| {
            (
                finding["file"].as_str().unwrap(),
                finding["line"].as_u64().unwrap(),
            )
        })
        .collect::<Vec<_>>();
    sites.sort_unstable();
    assert_eq!(
        sites,
        [
            ("jsx.test.tsx", 2),
            ("lookalikes.test.mts", 4),
            ("lookalikes.test.mts", 7),
            ("pins.test.mts", 1),
            ("pins.test.mts", 2),
            ("pins.test.mts", 4),
            ("pins.test.mts", 5),
            ("pins.test.mts", 6),
            ("pins.test.mts", 14),
            ("pins.test.mts", 26),
        ]
    );
    assert_eq!(
        report["custom"]["report"]["rules"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(report["non_js"]["report"]["rules"], serde_json::json!([]));
}

#[test]
fn invalid_utf8_test_file_rules_json_matches_snapshot() {
    assert_saved_fixture(
        "invalid_utf8_test_file_rules",
        &[
            c(
                "email",
                "test-email-domain-policy/invalid-utf8",
                ".no-mistakes.yml",
            ),
            c(
                "pins",
                "test-no-dependency-pins/fixture/invalid-utf8",
                ".no-mistakes.yml",
            ),
        ],
    );
}

#[test]
fn test_no_unmocked_dynamic_imports_json_matches_snapshot() {
    let dir = "test-no-unmocked-dynamic-imports/fixture/effort-low";
    assert_saved_fixture(
        "test_no_unmocked_dynamic_imports",
        &[
            c(
                "mock_bindings",
                "test-no-unmocked-dynamic-imports/fixture/mock-bindings",
                ".no-mistakes.yml",
            ),
            c("default_max", dir, ".no-mistakes-default-max.yml"),
            c("report", dir, ".no-mistakes-report.yml"),
            c("advise", dir, ".no-mistakes-advise.yml"),
            c("ignore", dir, ".no-mistakes-ignore.yml"),
            c(
                "disable_line",
                "test-no-unmocked-dynamic-imports/fixture/disable-line",
                ".no-mistakes.yml",
            ),
            c(
                "disable_file",
                "test-no-unmocked-dynamic-imports/fixture/disable-file",
                ".no-mistakes.yml",
            ),
        ],
    );
}

#[test]
fn vitest_ci_path_coverage_json_matches_snapshot() {
    let config = "../config/vitest_ci_path_coverage_appears_in_cli_json.yml";
    assert_saved_fixture(
        "vitest_ci_path_coverage",
        &[
            c("fail", "vitest-ci-path-coverage/fixture", config),
            c("pass", "vitest-ci-path-coverage/pass", config),
            c(
                "file_suppression",
                "vitest-ci-path-coverage/file-suppression",
                ".no-mistakes.yml",
            ),
        ],
    );
}

#[test]
fn vitest_project_mapping_json_matches_snapshot() {
    let config =
        "../config/generic_filesystem_rules_run_through_public_dispatch-vitest-project-mapping.yml";
    assert_saved_fixture(
        "vitest_project_mapping",
        &[
            c("unmapped", "vitest-project-mapping/fixture", config),
            // `helpers.ts` has no project and no test name, so it stays quiet.
            c(
                "test_directory",
                "vitest-project-mapping/test-directory",
                config,
            ),
            c(
                "file_suppression",
                "vitest-project-mapping/file-suppression",
                config,
            ),
            c(
                "dynamic_config",
                "vitest-project-mapping/dynamic-config",
                ".no-mistakes.yml",
            ),
        ],
    );
}

#[test]
fn vitest_test_correspondence_json_matches_snapshot() {
    assert_saved_fixture(
        "vitest_test_correspondence",
        &[
            correspondence("fail", "fail"),
            correspondence("file_suppression", "file-suppression"),
            correspondence("pass", "pass"),
            correspondence("source_to_test_fail", "source-to-test-fail"),
            correspondence("source_to_test_pass", "source-to-test-pass"),
            correspondence("test_to_source_fail", "test-to-source-fail"),
            correspondence("test_to_source_pass", "test-to-source-pass"),
            correspondence("stem_suffix", "stem-suffix-diagnostics"),
            correspondence("tsx_missing_test", "tsx-source-missing-test"),
            correspondence("declarations_pass", "declarations-pass"),
            correspondence("folder_index_pass", "folder-index-pass"),
            correspondence("scope_trailing_slash", "scope-trailing-slash"),
            correspondence("scope_dot_slash", "scope-dot-slash"),
            correspondence("scope_plain", "scope-plain"),
            correspondence("scope_normalized_clean", "scope-normalized-clean"),
            correspondence("scope_missing", "scope-missing"),
            correspondence("scope_empty", "scope-empty"),
            correspondence("scope_escaping", "scope-escaping"),
            correspondence("tests_dir_normalized", "tests-dir-normalized"),
        ],
    );
}
