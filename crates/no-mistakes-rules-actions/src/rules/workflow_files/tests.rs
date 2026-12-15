use super::super::tests::{
    discover_yaml_and_files, rule_fixture_root, TestActionsHost, TestConfig,
};
use super::super::{
    action_timeout_pair, docker_host_ports, download_integrity, vitest_project_selection,
};
use super::{no_poll_wait_job, pr_diff_range};
use no_mistakes_rule_kernel::config::analysis_policy::Unanalyzable;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::path::PathBuf;

type Check = fn(&TestActionsHost<'_>, &[PathBuf], bool) -> anyhow::Result<AnalysisDiagnostics>;

fn fixture(mode: &str) -> (PathBuf, TestConfig) {
    let root = no_mistakes_rule_kernel::paths::normalize_path(&rule_fixture_root(
        "github-actions-invalid-yaml",
    ));
    let path = root.parent().unwrap().join(format!("configs/{mode}.yml"));
    let config = serde_yaml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    (root, config)
}

#[test]
fn parsed_workflow_checks_apply_or_defer_file_suppression() {
    assert_eq!(super::gha_kind(".github/workflows/ci.yml"), Some(false));
    assert_eq!(super::gha_kind(".github/actions/a/action.yml"), Some(true));
    assert_eq!(super::gha_kind(".github/workflows/nested/ci.yml"), None);
    let (root, config) = fixture("advise");
    let files = ["control", "broken", "suppressed"]
        .map(|file| root.join(format!(".github/workflows/{file}.yml")));
    let host = TestActionsHost::new(&root, &config);
    let checks: [Check; 4] = [
        |h, f, d| docker_host_ports::diagnostics_with_files_and_sources(h, f, d),
        |h, f, d| vitest_project_selection::diagnostics_with_files_and_sources(h, f, d),
        |h, f, d| no_poll_wait_job::diagnostics_with_files_and_sources(h, f, d),
        |h, f, d| pr_diff_range::diagnostics_with_files_and_sources(h, f, d),
    ];
    for check in checks {
        let deferred = check(&host, &files, true).unwrap();
        assert_eq!(deferred.findings.len(), 1);
        assert_eq!(deferred.advisories.len(), 2);
        assert!(deferred
            .advisories
            .iter()
            .any(|row| row.file.ends_with("/suppressed.yml")));

        let suppressed = check(&host, &files, false).unwrap();
        assert_eq!(suppressed.findings, deferred.findings);
        assert_eq!(suppressed.advisories.len(), 1);
        assert_eq!(
            suppressed.advisories[0].file,
            ".github/workflows/broken.yml"
        );
    }
}

#[test]
fn standalone_docker_and_vitest_checks_discover_and_report_selected_yaml() {
    let (root, config) = fixture("report");
    let files = discover_yaml_and_files(&root);
    let host = TestActionsHost::new(&root, &config);
    let checks: [(Check, &str, bool); 2] = [
        (
            |h, f, d| docker_host_ports::diagnostics_with_files_and_sources(h, f, d),
            crate::docker_host_ports::RULE_ID,
            true,
        ),
        (
            |h, f, d| vitest_project_selection::diagnostics_with_files_and_sources(h, f, d),
            crate::vitest_project_selection::RULE_ID,
            false,
        ),
    ];
    for (check, rule_id, includes_other_project) in checks {
        let findings = check(&host, &files, false).unwrap().findings;
        let file_finding = |file: &str| findings.iter().find(|finding| finding.file == file);
        assert!(findings.iter().all(|finding| finding.rule == rule_id));
        let broken = file_finding(".github/workflows/broken.yml").unwrap();
        assert_eq!(broken.target.as_deref(), Some("unanalyzable"));
        assert_eq!(broken.line, 3);
        let control = file_finding(".github/workflows/control.yml").unwrap();
        assert_ne!(control.target.as_deref(), Some("unanalyzable"));
        assert!(file_finding(".github/workflows/outside.yml").is_none());
        assert!(file_finding(".github/workflows/suppressed.yml").is_none());
        assert_eq!(
            file_finding(".github/workflows/other-project.yml").is_some(),
            includes_other_project
        );
    }
}

#[test]
fn unreadable_selected_workflow_obeys_policy_for_all_six_rules() {
    let (root, mut config) = fixture("advise");
    let missing = ".github/workflows/broken.yml";
    let files = [
        root.join(missing),
        root.join(".github/workflows/control.yml"),
    ];
    let checks: [Check; 6] = [
        |h, f, d| action_timeout_pair::diagnostics_with_files_and_sources(h, f, d),
        |h, f, d| docker_host_ports::diagnostics_with_files_and_sources(h, f, d),
        |h, f, d| no_poll_wait_job::diagnostics_with_files_and_sources(h, f, d),
        |h, f, d| pr_diff_range::diagnostics_with_files_and_sources(h, f, d),
        |h, f, d| vitest_project_selection::diagnostics_with_files_and_sources(h, f, d),
        |h, f, d| download_integrity::diagnostics_with_files_and_sources(h, f, d),
    ];
    for (policy, findings, advisories) in [
        (Unanalyzable::Report, 1, 0),
        (Unanalyzable::Advise, 0, 1),
        (Unanalyzable::Ignore, 0, 0),
    ] {
        config.unanalyzable = Some(policy);
        let host = TestActionsHost::new(&root, &config);
        host.mark_unreadable(&files[0]);
        for check in checks {
            let output = check(&host, &files, false).unwrap();
            let for_missing = |rows: &[no_mistakes_rule_kernel::finding::RuleFinding]| {
                rows.iter().filter(|row| row.file == missing).count()
            };
            assert_eq!(for_missing(&output.findings), findings);
            assert_eq!(for_missing(&output.advisories), advisories);
            for row in output
                .findings
                .iter()
                .chain(&output.advisories)
                .filter(|row| row.file == missing)
            {
                assert_eq!(row.target.as_deref(), Some("unanalyzable"));
                assert_eq!(row.line, 1);
            }
        }
    }
}
