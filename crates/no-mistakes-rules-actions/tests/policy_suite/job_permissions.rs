use crate::common::{
    load_rule_config, rel_slash, rule_dir, rule_fixture_root, sort_findings, suppress_findings,
    walk_files,
};
use crate::gha_kind;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_actions::job_lines;
use no_mistakes_rules_actions::job_permissions::{check_source, Options, RULE_ID};
use std::path::Path;

fn run_scenario(
    root: &Path,
    opts: &Options,
    policy: Unanalyzable,
    suppress: bool,
) -> AnalysisDiagnostics {
    let mut output = AnalysisDiagnostics::default();
    for path in walk_files(root) {
        let rel = rel_slash(root, &path);
        if gha_kind(&rel) != Some(false) {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap();
        output.append(check_source(&rel, &source, policy, opts));
    }
    if suppress {
        suppress_findings(root, &mut output.findings);
        suppress_findings(root, &mut output.advisories);
    }
    sort_findings(&mut output.findings);
    sort_findings(&mut output.advisories);
    output
}

fn fixture_run(scenario: &str, suppress: bool) -> AnalysisDiagnostics {
    let root = rule_fixture_root(RULE_ID).join(scenario);
    let (opts, _, policy): (Options, _, _) =
        load_rule_config(&root.join(".no-mistakes.yml"), RULE_ID);
    run_scenario(&root, &opts, policy, suppress)
}

fn targets(findings: &[RuleFinding], file: &str) -> Vec<String> {
    let mut result: Vec<_> = findings
        .iter()
        .filter(|finding| finding.file.ends_with(file))
        .map(|finding| finding.target.clone().unwrap_or_default())
        .collect();
    result.sort();
    result
}

#[test]
fn inherited_writes_reach_regular_and_reusable_jobs() {
    let findings = fixture_run("fail", false).findings;
    assert_eq!(findings.len(), 4, "{findings:?}");
    assert_eq!(targets(&findings, "inherited.yml"), ["build", "call"]);
    assert_eq!(targets(&findings, "write-all.yaml"), ["build", "call"]);
    for finding in &findings {
        assert_eq!(finding.rule, RULE_ID);
        assert!(finding.line > 0);
        assert!(finding.message.contains("permissions"), "{finding:?}");
    }
    assert!(findings
        .iter()
        .any(|finding| finding.file.ends_with("inherited.yml")
            && finding.target.as_deref() == Some("build")
            && finding.line == 8));
    assert!(findings
        .iter()
        .any(|finding| finding.file.ends_with("inherited.yml")
            && finding.message.contains("id-token")));
}

#[test]
fn explicit_job_permissions_and_read_only_or_unspecified_roots_are_clean() {
    assert!(fixture_run("pass", true).findings.is_empty());
    assert!(fixture_run("pass", false).findings.is_empty());
}

#[test]
fn documented_scopes_keep_inherited_writes_definite_in_every_policy() {
    let root = rule_fixture_root(RULE_ID).join("scopes");
    let opts = Options::default();
    for policy in [
        Unanalyzable::Report,
        Unanalyzable::Advise,
        Unanalyzable::Ignore,
    ] {
        let output = run_scenario(&root, &opts, policy, false);
        assert!(
            output.advisories.is_empty(),
            "{policy:?}: {:?}",
            output.advisories
        );
        assert_eq!(
            output.findings.len(),
            2,
            "{policy:?}: {:?}",
            output.findings
        );
        assert_eq!(
            targets(&output.findings, "inherited.yml"),
            ["build", "call"]
        );
        for finding in &output.findings {
            assert!(finding.message.contains("repository-projects: write"));
        }
    }
}

#[test]
fn uncertain_permissions_follow_unanalyzable_policy() {
    let root = rule_fixture_root(RULE_ID).join("unresolved");
    let opts = Options::default();
    let reported = run_scenario(&root, &opts, Unanalyzable::Report, false).findings;
    for (file, target) in [
        ("expression.yml", "unanalyzable"),
        ("types.yml", "null-permissions"),
        ("types.yml", "list-permissions"),
        ("types.yml", "expression-permissions"),
        ("types.yml", "invalid-access"),
        ("types.yml", "unknown-scope"),
        ("malformed.yml", "unanalyzable"),
        ("jobs-shape.yml", "unanalyzable"),
        ("job-shapes.yml", "scalar-job"),
        ("job-shapes.yml", "null-job"),
        ("job-shapes.yml", "list-job"),
        ("missing-jobs.yml", "unanalyzable"),
        ("empty-jobs.yml", "unanalyzable"),
        ("root-null.yml", "unanalyzable"),
        ("root-invalid-access.yml", "unanalyzable"),
        ("root-unknown-scope.yml", "unanalyzable"),
        ("root-list.yml", "unanalyzable"),
    ] {
        assert!(
            reported
                .iter()
                .any(|finding| finding.file.ends_with(file)
                    && finding.target.as_deref() == Some(target)),
            "missing {file}/{target}: {reported:?}"
        );
    }
    for (policy, expected) in [
        (Unanalyzable::Advise, reported.len()),
        (Unanalyzable::Ignore, 0),
    ] {
        let output = run_scenario(&root, &opts, policy, false);
        assert!(output.findings.is_empty(), "{:?}", output.findings);
        assert_eq!(output.advisories.len(), expected);
    }
}

#[test]
fn unknown_scope_policy_keeps_independent_known_write() {
    let root = rule_fixture_root(RULE_ID).join("mixed");
    let opts = Options::default();
    for (policy, unresolved_findings, unresolved_advisories) in [
        (Unanalyzable::Report, 1, 0),
        (Unanalyzable::Advise, 0, 1),
        (Unanalyzable::Ignore, 0, 0),
    ] {
        let output = run_scenario(&root, &opts, policy, false);
        assert_eq!(
            targets(&output.findings, "mixed.yml"),
            if unresolved_findings == 1 {
                vec!["build", "unanalyzable"]
            } else {
                vec!["build"]
            }
        );
        assert_eq!(output.advisories.len(), unresolved_advisories);
        if unresolved_advisories == 1 {
            assert_eq!(output.advisories[0].target.as_deref(), Some("unanalyzable"));
        }
    }
}

#[test]
fn next_line_line_and_file_directives_hide_inherited_writes() {
    let unsuppressed = fixture_run("suppression", false).findings;
    assert_eq!(unsuppressed.len(), 4, "{unsuppressed:?}");
    let visible = fixture_run("suppression", true).findings;
    assert_eq!(targets(&visible, "directives.yml"), ["visible"]);
    assert_eq!(visible.len(), 1, "{visible:?}");
}

#[test]
fn flow_quoted_keys_aliases_and_merges_do_not_hide_inherited_writes() {
    let output = fixture_run("flow", false);
    let all: Vec<_> = output
        .findings
        .iter()
        .chain(output.advisories.iter())
        .collect();
    for (file, target) in [
        ("flow.yml", "quoted-job"),
        ("alias.yml", "inherited"),
        ("merge.yml", "merged"),
    ] {
        assert!(
            all.iter()
                .any(|finding| finding.file.ends_with(file)
                    && finding.target.as_deref() == Some(target)),
            "missing {file}/{target}: {all:?}"
        );
    }
    assert!(!all
        .iter()
        .any(|finding| finding.target.as_deref() == Some("explicit")));
}

#[test]
fn merge_and_nonmapping_shapes_report_uncertainty_without_hiding_explicit_jobs() {
    let findings = fixture_run("edge", false).findings;
    for (file, target) in [
        ("job-merge.yml", "merged"),
        ("job-merge.yml", "explicit"),
        ("jobs-merge.yml", "unanalyzable"),
        ("jobs-merge.yml", "explicit"),
        ("root-list.yml", "unanalyzable"),
        ("nonstring-job.yml", "unanalyzable"),
        ("nonstring-job.yml", "explicit"),
        ("root-merge.yml", "unanalyzable"),
        ("root-merge.yml", "explicit"),
        ("permissions-merge.yml", "unanalyzable"),
        ("permissions-merge.yml", "build"),
        ("nonstring-scope.yml", "unanalyzable"),
        ("nonstring-scope.yml", "build"),
    ] {
        assert!(
            findings
                .iter()
                .any(|finding| finding.file.ends_with(file)
                    && finding.target.as_deref() == Some(target)),
            "missing {file}/{target}: {findings:?}"
        );
    }
    let merged: Vec<_> = findings
        .iter()
        .filter(|finding| {
            finding.file.ends_with("job-merge.yml") && finding.target.as_deref() == Some("merged")
        })
        .collect();
    assert_eq!(
        merged.len(),
        1,
        "job merge must not prove an inherited write: {merged:?}"
    );
    assert!(merged[0].message.contains("cannot determine"));
    let jobs_merge: Vec<_> = findings
        .iter()
        .filter(|finding| {
            finding.file.ends_with("jobs-merge.yml")
                && finding.target.as_deref() == Some("unanalyzable")
        })
        .collect();
    assert_eq!(jobs_merge.len(), 1, "{jobs_merge:?}");
    assert!(jobs_merge[0].message.contains("merge"));
}

#[test]
fn unknown_job_permissions_locate_the_key_for_line_suppression() {
    let raw = fixture_run("permission-suppression", false).findings;
    assert_eq!(raw.len(), 4, "{raw:?}");
    for (target, line) in [("next-line", 7), ("same-line", 13), ("visible", 19)] {
        assert!(
            raw.iter()
                .any(|finding| finding.file.ends_with("job-unknown.yml")
                    && finding.target.as_deref() == Some(target)
                    && finding.line == line),
            "missing {target}:{line}: {raw:?}"
        );
    }
    let visible = fixture_run("permission-suppression", true).findings;
    assert_eq!(visible.len(), 1, "{visible:?}");
    assert_eq!(visible[0].target.as_deref(), Some("visible"));
}

#[test]
fn job_location_fallback_uses_the_job_or_jobs_declaration() {
    let root = rule_fixture_root(RULE_ID).join("fail");
    let source = std::fs::read_to_string(root.join(".github/workflows/inherited.yml")).unwrap();
    let locations = job_lines::collect(&source);
    assert_eq!(locations.job_permissions_line("build"), 8);
    assert_eq!(locations.job_permissions_line("missing-job"), 7);
}

#[test]
fn ceilings_enforce_default_per_job_raise_and_suppression() {
    let root = rule_fixture_root(RULE_ID).join("ceiling");
    let cfg_dir = rule_dir(RULE_ID).join("configs");

    let (default_opts, _, default_policy): (Options, _, _) =
        load_rule_config(&cfg_dir.join("ceiling-default.yml"), RULE_ID);
    let findings = run_scenario(&root, &default_opts, default_policy, true).findings;
    let mut by_file_target: Vec<_> = findings
        .iter()
        .map(|f| (f.file.as_str(), f.target.as_deref().unwrap_or("")))
        .collect();
    let mut expected = vec![
        (".github/workflows/default-ceiling.yml", "lower-contents"),
        (".github/workflows/default-ceiling.yml", "write-actions"),
        (".github/workflows/default-ceiling.yml", "read-all-job"),
        (".github/workflows/default-ceiling.yml", "write-all-job"),
        (".github/workflows/inherited-ceiling.yml", "inherited-over"),
        (
            ".github/workflows/per-job-raise.yml",
            "shard-coverage-write",
        ),
        (".github/workflows/per-job-raise.yml", "plain-shard"),
        (".github/workflows/suppressed.yml", "visible"),
        (".github/workflows/unlisted.yml", "unlisted-job"),
        (".github/workflows/unspecified-perms.yml", "unspecified"),
    ];
    by_file_target.sort_unstable();
    expected.sort_unstable();
    assert_eq!(by_file_target, expected);

    let (scoped_opts, _, scoped_policy): (Options, _, _) =
        load_rule_config(&cfg_dir.join("ceiling-scoped.yml"), RULE_ID);
    let scoped_findings = run_scenario(&root, &scoped_opts, scoped_policy, true).findings;
    let mut scoped_targets: Vec<_> = scoped_findings
        .iter()
        .map(|f| (f.file.as_str(), f.target.as_deref().unwrap_or("")))
        .collect();
    scoped_targets.sort_unstable();
    assert_eq!(
        scoped_targets,
        [
            (".github/workflows/per-job-raise.yml", "plain-shard"),
            (
                ".github/workflows/per-job-raise.yml",
                "shard-coverage-write"
            ),
        ]
    );
}
