use no_mistakes::codebase::rules::run_filesystem_rules;
use std::path::Path;

#[test]
fn configured_actions_rules_dispatch_saved_fixtures_across_families() {
    let rules_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/rules");
    for (dir_name, fixture_rel, config_rel, expected_rule) in [
        (
            "github-actions-runner-policy",
            "fixture/matrix-scalars",
            Some("configs/matrix-scalars.yml"),
            "github-actions-runner-policy",
        ),
        (
            "github-actions-job-permissions",
            "fixture/fail",
            Some("configs/default.yml"),
            "github-actions-job-permissions",
        ),
        (
            "github-actions-no-poll-wait-job",
            "fixture/report",
            Some("configs/report.yml"),
            "github-actions-no-poll-wait-job",
        ),
        (
            "github-actions-secret-allowlist",
            "fixture/fail",
            None,
            "github-actions-secret-allowlist",
        ),
        (
            "github-actions-consistent-action-pins",
            "fixture/fail",
            None,
            "github-actions-consistent-action-pins",
        ),
    ] {
        let dir = rules_dir.join(dir_name);
        let root = dir.join(fixture_rel);
        let config_path = config_rel.map(|rel| dir.join(rel));
        let findings = run_filesystem_rules(&root, config_path.as_deref()).unwrap();
        assert!(
            findings.iter().any(|finding| finding.rule == expected_rule),
            "expected at least one finding for {expected_rule}, got {findings:?}"
        );
    }
}
