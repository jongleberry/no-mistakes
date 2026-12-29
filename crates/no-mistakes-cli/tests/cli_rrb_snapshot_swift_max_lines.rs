use super::check_json_case::case;
use super::check_json_snapshot::assert_saved_fixture_report;

type Case = (&'static str, std::path::PathBuf, std::path::PathBuf);

fn c(label: &'static str, dir: &str, config: &str) -> Case {
    case(label, &format!("test-cases/rules/{dir}"), config)
}

#[test]
fn swift_max_lines_per_file_json_matches_snapshot() {
    let fail = "swift-max-lines-per-file/fixture/fail";
    let config = |name: &str| format!("../../configs/{name}.yml");
    let syntax = "swift-max-lines-per-file/fixture/syntax-error";
    let utf8 = "swift-max-lines-per-file/fixture/invalid-utf8";
    let reports = assert_saved_fixture_report(
        "swift_max_lines_per_file",
        &[
            c("fail", fail, ".no-mistakes.yml"),
            c("under_limit", fail, &config("under-limit")),
            c("disabled", fail, &config("disabled")),
            c("test_max_exceeded", fail, &config("test-max-exceeded")),
            c(
                "disable_line",
                "swift-max-lines-per-file/fixture/suppression",
                &config("suppression"),
            ),
            c(
                "first_line_next_line_directive",
                "swift-max-lines-per-file/fixture/suppression-next-line",
                &config("suppression"),
            ),
            c(
                "allow_audit",
                "swift-max-lines-per-file/fixture/allow-audit",
                ".no-mistakes.yml",
            ),
            c(
                "custom_test_roots",
                "swift-max-lines-per-file/fixture/test-roots",
                &config("custom-test-roots"),
            ),
            c(
                "roots",
                "swift-max-lines-per-file/fixture/roots",
                &config("roots"),
            ),
            c("syntax_report", syntax, &config("unanalyzable-report")),
            c("syntax_advise", syntax, &config("unanalyzable-advise")),
            c("syntax_ignore", syntax, &config("unanalyzable-ignore")),
            c("utf8_report", utf8, &config("unanalyzable-report")),
            c("utf8_advise", utf8, &config("unanalyzable-advise")),
            c("utf8_ignore", utf8, &config("unanalyzable-ignore")),
        ],
        &[],
        &[],
    );
    assert_eq!(reports["under_limit"]["exitCode"], 0);
    assert_eq!(reports["disabled"]["exitCode"], 0);
    for (prefix, bad_file, definite_file) in [
        ("syntax", "Broken.swift", "ValidOverLimit.swift"),
        ("utf8", "bad.swift", "definite.swift"),
    ] {
        for (mode, expected_rules, expected_advisories) in
            [("report", 2, 0), ("advise", 1, 1), ("ignore", 1, 1)]
        {
            let label = format!("{prefix}_{mode}");
            let result = &reports[label.as_str()];
            assert_eq!(result["exitCode"], 1, "{label}: {result}");
            let rules = result["report"]["rules"].as_array().unwrap();
            let advisories = result["report"]["advisories"].as_array().unwrap();
            assert_eq!(rules.len(), expected_rules, "{label}: {result}");
            assert_eq!(advisories.len(), expected_advisories, "{label}: {result}");
            assert!(rules.iter().any(|f| f["file"] == definite_file), "{label}");
            assert_eq!(
                rules
                    .iter()
                    .any(|f| f["file"] == bad_file && f["target"] == "unanalyzable"),
                mode == "report",
                "{label}"
            );
            assert_eq!(
                advisories
                    .iter()
                    .any(|f| f["file"] == bad_file && f["target"] == "unanalyzable"),
                mode == "advise",
                "{label}"
            );
        }
    }
}

#[test]
fn swift_multiline_literal_counts_block_comment_text() {
    assert_saved_fixture_report(
        "swift_multiline_literal",
        &[c(
            "literal",
            "swift-max-lines-per-file/fixture/literal",
            ".no-mistakes.yml",
        )],
        &[],
        &[],
    );
}
