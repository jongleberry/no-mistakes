use super::{assert_saved_fixture_report, c};

const ALL: &str = "../config/all-workflows.yml";
const FILTER_WORKFLOW_ONLY: &str = "../config/filter-workflow-only.yml";

#[test]
fn vitest_ci_path_coverage_callers_json_matches_snapshot() {
    let cases = [
        ("pull_request", "pull-request", ALL, 0),
        (
            "caller_not_selected",
            "pull-request",
            FILTER_WORKFLOW_ONLY,
            0,
        ),
        ("nested", "nested", ALL, 0),
        ("nested_uncalled", "nested-uncalled", ALL, 1),
        ("own_paths", "own-paths", ALL, 0),
        ("own_paths_uncalled", "own-paths-uncalled", ALL, 1),
        (
            "own_paths_cover_uncalled",
            "own-paths-cover-uncalled",
            ALL,
            0,
        ),
        ("self_reference", "self-reference", ALL, 0),
        ("caller_paths", "caller-paths", ALL, 2),
        ("caller_limits", "caller-limits", ALL, 2),
        ("caller_paths_cover", "caller-paths-cover", ALL, 0),
        ("dispatch_only", "dispatch-only", ALL, 2),
        ("uncalled", "uncalled", ALL, 1),
        ("uncalled_narrow_filter", "uncalled-narrow-filter", ALL, 2),
        ("cycle", "cycle", ALL, 1),
        ("cycle_with_pull_request", "cycle-with-pull-request", ALL, 0),
    ];
    let saved = cases.map(|(label, scenario, config, _)| {
        let dir = format!("vitest-ci-path-coverage/reusable/{scenario}");
        c(label, &dir, config)
    });
    let reports = assert_saved_fixture_report("vitest_ci_path_callers", &saved, &[], &[]);
    for (label, _, _, expected) in cases {
        let findings = reports[label]["report"]["rules"].as_array().unwrap();
        assert_eq!(findings.len(), expected, "{label}: {findings:#?}");
    }
}
