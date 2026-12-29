use super::check_json_snapshot::{assert_saved_fixture, assert_saved_fixture_report, rules_path};
use super::git_tracked_rule::materialize_tracked;

const RULE: &str = "github-actions-download-integrity";

#[test]
fn github_actions_download_integrity_matrix_skips() {
    let report = assert_saved_fixture_report(
        "github_actions_download_integrity_matrix_skips",
        &[(
            "matrix",
            rules_path(RULE, "fixture", "matrix-skips"),
            rules_path(RULE, "configs", "line-skips-line.yml"),
        )],
        &[],
        &[],
    );
    assert_finding_locations(&report["matrix"], &[(".github/workflows/ci.yml", 57)]);
}

#[test]
fn github_actions_download_integrity_matrix_commands() {
    let report = assert_saved_fixture_report(
        "github_actions_download_integrity_matrix_commands",
        &[(
            "matrix",
            rules_path(RULE, "fixture", "matrix-commands"),
            rules_path(RULE, "configs", "fail.yml"),
        )],
        &[],
        &[],
    );
    assert_finding_locations(
        &report["matrix"],
        &[
            (".github/workflows/ci.yml", 12),
            (".github/workflows/ci.yml", 13),
        ],
    );
}

#[test]
fn github_actions_download_integrity_shell_env_writes_match_snapshot() {
    let report = assert_saved_fixture_report(
        "github_actions_download_integrity_shell_env_writes",
        &[(
            "step-writes",
            rules_path(RULE, "fixture", "shell-env-writes"),
            rules_path(RULE, "configs", "url-assignments.yml"),
        )],
        &[],
        &[],
    );
    assert_finding_locations(
        &report["step-writes"],
        &[
            (".github/workflows/env.yml", 9),
            (".github/workflows/env.yml", 39),
        ],
    );
}

#[test]
fn github_actions_download_integrity_json_matches_snapshot() {
    assert_saved_fixture(
        "github_actions_download_integrity",
        &[
            (
                "fail",
                rules_path(RULE, "fixture", "fail"),
                rules_path(RULE, "configs", "fail.yml"),
            ),
            (
                "helpers",
                rules_path(RULE, "fixture", "helpers"),
                rules_path(RULE, "configs", "helpers.yml"),
            ),
            (
                "empty-hosts",
                rules_path(RULE, "fixture", "empty-hosts"),
                rules_path(RULE, "configs", "empty-hosts.yml"),
            ),
            (
                "pass",
                rules_path(RULE, "fixture", "pass"),
                rules_path(RULE, "configs", "pass.yml"),
            ),
            (
                "abstain",
                rules_path(RULE, "fixture", "abstain"),
                rules_path(RULE, "configs", "abstain.yml"),
            ),
            (
                "disabled_file",
                rules_path(RULE, "fixture", "suppressions"),
                rules_path(RULE, "configs", "abstain.yml"),
            ),
            (
                "edges",
                rules_path(RULE, "fixture", "edges"),
                rules_path(RULE, "configs", "edges.yml"),
            ),
            (
                "port-bracket",
                rules_path(RULE, "fixture", "fail"),
                rules_path(RULE, "configs", "port-bracket.yml"),
            ),
        ],
    );
}

#[test]
fn github_actions_download_integrity_scopes_and_sequencing_match_snapshot() {
    for (snapshot, fixture, configs) in [
        (
            "github_actions_download_integrity_step_env",
            "step-env",
            &["fail"][..],
        ),
        (
            "github_actions_download_integrity_step_env_unquoted",
            "step-env-unquoted",
            &["fail"][..],
        ),
        (
            "github_actions_download_integrity_builtin_writes",
            "builtin-writes",
            &["fail"][..],
        ),
        (
            "github_actions_download_integrity_shell_source",
            "shell-source",
            &["fail", "shell-source", "shell-source-low"][..],
        ),
        (
            "github_actions_download_integrity_coverage_controls",
            "coverage-controls",
            &["fail", "strict-sequencing", "strict-sequencing-low"][..],
        ),
        (
            "github_actions_download_integrity_empty_args",
            "empty-args",
            &["fail", "strict-sequencing"][..],
        ),
        (
            "github_actions_download_integrity_review_shapes",
            "review-shapes",
            &["fail", "strict-sequencing", "strict-sequencing-low"][..],
        ),
        (
            "github_actions_download_integrity_strict_sequencing",
            "strict-sequencing",
            &["fail", "strict-sequencing", "strict-sequencing-low"][..],
        ),
    ] {
        // Shell sources need a Git index; a `git archive` checkout has none.
        let tracked = (fixture == "shell-source")
            .then(|| materialize_tracked(&rules_path(RULE, "fixture", fixture)));
        let cases = configs
            .iter()
            .map(|&config| {
                (
                    config,
                    tracked.as_ref().map_or_else(
                        || rules_path(RULE, "fixture", fixture),
                        |dir| dir.path().to_path_buf(),
                    ),
                    rules_path(RULE, "configs", &format!("{config}.yml")),
                )
            })
            .collect::<Vec<_>>();
        assert_saved_fixture(snapshot, &cases);
    }
}

#[test]
fn github_actions_download_integrity_url_assignments_match_snapshot() {
    let cases = [
        ("max", "url-assignments.yml"),
        ("low", "url-assignments-low.yml"),
        ("strict", "url-assignments-strict.yml"),
    ]
    .map(|(label, config)| {
        (
            label,
            rules_path(RULE, "fixture", "url-assignments"),
            rules_path(RULE, "configs", config),
        )
    });
    let report = assert_saved_fixture_report(
        "github_actions_download_integrity_url_assignments",
        &cases,
        &[],
        &[],
    );
    let workflow = ".github/workflows/downloads.yml";
    for (label, lines) in [
        ("max", &[9, 19, 28, 29, 42, 59][..]),
        (
            "low",
            &[9, 12, 19, 21, 22, 23, 24, 28, 29, 41, 42, 48, 49, 59][..],
        ),
        ("strict", &[9, 19, 28, 29, 42, 51, 59][..]),
    ] {
        let expected = lines
            .iter()
            .map(|&line| (workflow, line))
            .collect::<Vec<_>>();
        assert_finding_locations(&report[label], &expected);
    }
}

#[test]
fn github_actions_download_integrity_line_skips_match_snapshot() {
    let tracked = materialize_tracked(&rules_path(RULE, "fixture", "line-skips"));
    let cases = ["default", "step", "line"].map(|label| {
        (
            label,
            tracked.path().to_path_buf(),
            rules_path(RULE, "configs", &format!("line-skips-{label}.yml")),
        )
    });
    let report = assert_saved_fixture_report(
        "github_actions_download_integrity_line_skips",
        &cases,
        &[],
        &[],
    );
    assert_eq!(report["default"], report["step"]);
    let workflow = ".github/workflows/downloads.yml";
    let quoted = ".github/workflows/quoted.yml";
    assert_finding_locations(
        &report["default"],
        &[(workflow, 28), (workflow, 35), (quoted, 10)],
    );
    assert_finding_locations(
        &report["line"],
        &[
            (".github/actions/download/action.yml", 10),
            (workflow, 9),
            (workflow, 13),
            (workflow, 17),
            (workflow, 22),
            (workflow, 25),
            (workflow, 28),
            (workflow, 33),
            (workflow, 35),
            (workflow, 39),
            (".github/workflows/flow.yml", 1),
            (".github/workflows/flow.yml", 1),
            (".github/workflows/folded.yml", 8),
            (".github/workflows/folded.yml", 8),
            (quoted, 10),
            ("scripts/download.sh", 4),
            ("scripts/download.sh", 6),
        ],
    );
}

#[test]
fn github_actions_download_integrity_syntax_regressions_match_snapshot() {
    let report = assert_saved_fixture_report(
        "github_actions_download_integrity_syntax_regressions",
        &[(
            "line",
            rules_path(RULE, "fixture", "syntax-regressions"),
            rules_path(RULE, "configs", "syntax-regressions.yml"),
        )],
        &[],
        &[],
    );
    assert_finding_locations(
        &report["line"],
        &[
            (".github/workflows/anchored.yml", 8),
            (".github/workflows/anchored.yml", 9),
            (".github/workflows/backticks.yml", 11),
            (".github/workflows/backticks.yml", 15),
            (".github/workflows/crlf.yml", 7),
            (".github/workflows/expansion-edges.yml", 8),
            (".github/workflows/expansion-edges.yml", 11),
            (".github/workflows/expansion-edges.yml", 19),
            (".github/workflows/expansion-edges.yml", 23),
            (".github/workflows/expansion-edges.yml", 30),
            (".github/workflows/expansion-edges.yml", 32),
            (".github/workflows/heredoc.yml", 15),
        ],
    );
}

fn assert_finding_locations(report: &serde_json::Value, expected: &[(&str, u64)]) {
    assert_eq!(report["exitCode"], 1, "{report}");
    let mut actual = report["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| {
            assert_eq!(finding["rule"], RULE);
            (
                finding["file"].as_str().unwrap(),
                finding["line"].as_u64().unwrap(),
            )
        })
        .collect::<Vec<_>>();
    actual.sort_unstable();
    assert_eq!(actual, expected);
}

#[test]
fn github_actions_download_integrity_heredoc_same_line_matches_snapshot() {
    let report = assert_saved_fixture_report(
        "github_actions_download_integrity_heredoc_same_line",
        &[(
            "fail",
            rules_path(RULE, "fixture", "heredoc-same-line"),
            rules_path(RULE, "configs", "fail.yml"),
        )],
        &[],
        &[],
    );
    assert_finding_locations(&report["fail"], &[(".github/workflows/heredoc.yml", 12)]);
}

#[test]
fn github_actions_download_integrity_nested_commands_match_snapshot() {
    let cases = [
        ("max", "fail"),
        ("low", "url-assignments-low"),
        ("strict", "strict-sequencing"),
        ("line", "nested-lines"),
        ("strict-line", "nested-strict-lines"),
    ]
    .map(|(label, config)| {
        (
            label,
            rules_path(RULE, "fixture", "nested-downloads"),
            rules_path(RULE, "configs", &format!("{config}.yml")),
        )
    });
    let mut cases = cases.to_vec();
    cases.push((
        "issue",
        rules_path(RULE, "fixture", "nested-downloads-issue"),
        rules_path(RULE, "configs", "fail.yml"),
    ));
    assert_saved_fixture("github_actions_download_integrity_nested", &cases);
}

#[test]
fn github_actions_download_integrity_nested_clean_twin_passes() {
    let cases =
        [("clean", "fail"), ("strict-line", "nested-strict-lines")].map(|(label, config)| {
            (
                label,
                rules_path(RULE, "fixture", "nested-downloads-clean"),
                rules_path(RULE, "configs", &format!("{config}.yml")),
            )
        });
    let report = assert_saved_fixture_report(
        "github_actions_download_integrity_nested_clean",
        &cases,
        &[],
        &[],
    );
    assert_eq!(report["clean"]["exitCode"], 0, "{report:?}");
    assert_eq!(report["strict-line"]["exitCode"], 0, "{report:?}");
}

#[test]
fn github_actions_download_integrity_tree_nested_forms_match_snapshot() {
    let fail = rules_path(RULE, "configs", "fail.yml");
    assert_saved_fixture(
        "github_actions_download_integrity_tree_nested_forms",
        &[
            (
                "nested",
                rules_path(RULE, "fixture", "tree-nested-forms"),
                fail.clone(),
            ),
            (
                "clean",
                rules_path(RULE, "fixture", "tree-nested-forms-clean"),
                fail,
            ),
        ],
    );
}

#[test]
fn curl_api_requests_keep_consumed_responses() {
    let root = rules_path(RULE, "fixture", "api-requests");
    assert_saved_fixture(
        "curl_api_requests",
        &[
            ("requests", root.clone(), root.join(".no-mistakes.yml")),
            (
                "options-low",
                rules_path(RULE, "fixture", "api-options"),
                rules_path(RULE, "configs", "url-assignments-low.yml"),
            ),
            (
                "options",
                rules_path(RULE, "fixture", "api-options"),
                rules_path(RULE, "configs", "fail.yml"),
            ),
        ],
    );
}

#[test]
fn curl_exec_redirects_stay_in_their_shell() {
    let root = rules_path(RULE, "fixture", "exec-scope");
    let report = assert_saved_fixture_report(
        "curl_exec_redirects",
        &[("scope", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let file = ".github/actions/records/action.yml";
    assert_finding_locations(
        &report["scope"],
        &[
            (file, 7),
            (file, 11),
            (file, 19),
            (file, 20),
            (file, 24),
            (file, 29),
            (file, 35),
            (file, 38),
            (file, 43),
            (file, 55),
            (file, 63),
            (file, 67),
            (file, 73),
            (file, 79),
            (file, 80),
            (file, 83),
        ],
    );
}

#[test]
fn curl_exec_send_scope_depends_on_stdout_but_downloads_do_not() {
    let root = rules_path(RULE, "fixture", "exec-forms");
    let report = assert_saved_fixture_report(
        "curl_exec_forms",
        &[
            (
                "backticks",
                rules_path(RULE, "fixture", "exec-backticks"),
                rules_path(RULE, "configs", "exec-report.yml"),
            ),
            ("forms", root.clone(), root.join(".no-mistakes.yml")),
            (
                "ignore",
                root.clone(),
                rules_path(RULE, "configs", "exec-ignore.yml"),
            ),
            (
                "report",
                root,
                rules_path(RULE, "configs", "exec-report.yml"),
            ),
        ],
        &[],
        &[],
    );
    let file = ".github/actions/forms/action.yml";
    let expected = [
        8, 9, 14, 18, 19, 23, 24, 28, 29, 34, 39, 44, 49, 54, 59, 64, 69,
    ];
    let workflow = ".github/workflows/branches.yml";
    let mut expected = expected.map(|line| (file, line)).to_vec();
    expected.extend([8, 20, 27, 35, 48].map(|line| (workflow, line)));
    assert_finding_locations(&report["forms"], &expected);
    assert_finding_locations(&report["ignore"], &expected);
    let mut lines = report["report"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|finding| finding["file"] == workflow)
        .map(|finding| finding["line"].as_u64().unwrap())
        .collect::<Vec<_>>();
    lines.sort_unstable();
    assert_eq!(
        lines,
        [8, 16, 20, 24, 27, 28, 32, 35, 36, 40, 48, 52, 56, 60, 64, 68]
    );
}
