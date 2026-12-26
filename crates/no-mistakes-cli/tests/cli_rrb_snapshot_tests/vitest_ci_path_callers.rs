use super::{assert_saved_fixture_report, c};

const ALL: &str = "../config/all-workflows.yml";
const FILTER_WORKFLOW_ONLY: &str = "../config/filter-workflow-only.yml";
const REPORT: &str = "../config/unanalyzable-report.yml";
const IGNORE: &str = "../config/unanalyzable-ignore.yml";

#[test]
fn vitest_ci_path_coverage_callers_json_matches_snapshot() {
    let cases = [
        ("pull_request", "pull-request", ALL, 0, 0),
        (
            "caller_not_selected",
            "pull-request",
            FILTER_WORKFLOW_ONLY,
            0,
            0,
        ),
        ("nested", "nested", ALL, 0, 0),
        ("nested_uncalled", "nested-uncalled", ALL, 0, 1),
        ("own_paths", "own-paths", ALL, 0, 0),
        ("own_paths_uncalled", "own-paths-uncalled", ALL, 2, 0),
        (
            "own_paths_cover_uncalled",
            "own-paths-cover-uncalled",
            ALL,
            0,
            0,
        ),
        ("self_reference", "self-reference", ALL, 0, 0),
        ("caller_paths", "caller-paths", ALL, 2, 0),
        ("caller_limits", "caller-limits", ALL, 2, 0),
        ("caller_paths_cover", "caller-paths-cover", ALL, 0, 0),
        ("caller_bad_glob", "caller-bad-glob", ALL, 0, 1),
        ("caller_bad_glob_report", "caller-bad-glob", REPORT, 1, 0),
        ("caller_bad_glob_ignore", "caller-bad-glob", IGNORE, 0, 0),
        (
            "caller_bad_glob_with_known_filter",
            "caller-bad-glob-with-known-filter",
            ALL,
            0,
            1,
        ),
        (
            "caller_bad_glob_with_known_filter_report",
            "caller-bad-glob-with-known-filter",
            REPORT,
            1,
            0,
        ),
        (
            "caller_bad_glob_with_known_filter_ignore",
            "caller-bad-glob-with-known-filter",
            IGNORE,
            0,
            0,
        ),
        (
            "caller_bad_glob_covered",
            "caller-bad-glob-covered",
            ALL,
            0,
            0,
        ),
        ("dispatch_only", "dispatch-only", ALL, 2, 0),
        ("uncalled", "uncalled", ALL, 0, 1),
        ("uncalled_report", "uncalled", REPORT, 1, 0),
        ("uncalled_ignore", "uncalled", IGNORE, 0, 0),
        ("uncalled_suppressed", "uncalled-suppressed", ALL, 0, 0),
        (
            "uncalled_suppressed_report",
            "uncalled-suppressed",
            REPORT,
            0,
            0,
        ),
        (
            "uncalled_with_known_filter",
            "uncalled-with-known-filter",
            ALL,
            2,
            1,
        ),
        (
            "uncalled_with_covering_filter",
            "uncalled-with-covering-filter",
            ALL,
            0,
            0,
        ),
        (
            "uncalled_narrow_filter",
            "uncalled-narrow-filter",
            ALL,
            2,
            0,
        ),
        ("cycle", "cycle", ALL, 0, 1),
        (
            "cycle_with_pull_request",
            "cycle-with-pull-request",
            ALL,
            0,
            0,
        ),
    ];
    let saved = cases.map(|(label, scenario, config, _, _)| {
        let dir = format!("vitest-ci-path-coverage/reusable/{scenario}");
        c(label, &dir, config)
    });
    let reports = assert_saved_fixture_report("vitest_ci_path_callers", &saved, &[], &[]);
    for (label, _, _, expected_rules, expected_advisories) in cases {
        let report = &reports[label]["report"];
        let findings = report["rules"].as_array().unwrap();
        let advisories = report["advisories"].as_array().unwrap();
        assert_eq!(findings.len(), expected_rules, "{label}: {findings:#?}");
        assert_eq!(
            advisories.len(),
            expected_advisories,
            "{label}: {advisories:#?}"
        );
    }
}
