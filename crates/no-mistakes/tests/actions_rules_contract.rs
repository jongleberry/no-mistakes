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

#[test]
fn actions_rules_edits_route_to_crate_and_contract_without_workspace_fallback() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let generic_checks = |files: &[&str]| {
        let args = no_mistakes::impacted_checks::ImpactedChecksArgs {
            files: files.iter().map(|f| (*f).into()).collect(),
            root: repo_root.clone(),
            config: None,
            tsconfig: None,
            base: None,
            head: None,
            changed_file: Vec::new(),
            changed_files: None,
            diff: None,
            diff_stdin: false,
            diff_command: None,
            diff_content: None,
            format: None,
            json: false,
            environment: "pre-push".to_string(),
            generic_only: true,
            skip_always: false,
            timings: false,
            diagnose_empty: false,
        };
        let report = no_mistakes::impacted_checks::generate_impacted_checks(&args).unwrap();
        assert!(!report.fallback_triggered, "{files:?}");
        let mut names: Vec<String> = report
            .checks
            .into_iter()
            .filter(|check| {
                matches!(
                    check.command.first().map(String::as_str),
                    Some("cargo" | "node")
                )
            })
            .map(|check| check.name)
            .collect();
        names.sort();
        names
    };

    assert_eq!(
        generic_checks(&[
            "crates/no-mistakes-rules-actions/src/runner_policy/scan.rs",
            "crates/no-mistakes-rules-actions/src/secret_allowlist.rs",
            "crates/no-mistakes-rules-actions/Cargo.toml",
        ]),
        vec![
            "rust-actions-rules-contract",
            "rust-actions-rules-validation"
        ],
    );

    assert_eq!(
        generic_checks(&[
            "test-cases/rules/github-actions-runner-policy/fixture/matrix/ci.yml",
            "test-cases/rules/github-actions-cache-key-policy/fixture/policy/.github/workflows/shared.yml",
            "test-cases/rules/github-actions-job-permissions/fixture/edge/.github/workflows/job-merge.yml",
            "test-cases/rules/github-actions-checkout-credentials/fixture/ref-safety/.no-mistakes.yml",
            "test-cases/rules/github-actions-secret-allowlist/fixture/edges/.no-mistakes.yml",
            "test-cases/rules/github-actions-consistent-action-pins/fixture/pass/.no-mistakes.yml",
        ]),
        vec!["rust-actions-rules-validation"],
    );

    assert_eq!(
        generic_checks(&[
            "crates/no-mistakes/src/codebase/rules/github_actions_runner_policy.rs",
            "crates/no-mistakes/src/codebase/rules/github_actions_secret_allowlist.rs",
            "crates/no-mistakes/src/codebase/rules/github_actions_consistent_action_pins.rs",
        ]),
        vec![
            "rust-actions-rules-contract",
            "rust-architecture-validation"
        ],
    );

    assert_eq!(
        generic_checks(&["crates/no-mistakes/tests/actions_rules_contract.rs"]),
        vec!["rust-actions-rules-contract"],
    );
    assert_eq!(
        generic_checks(&["crates/no-mistakes/tests/actions-rules-contract.cjs"]),
        vec!["rust-actions-rules-native-contract"],
    );
    assert_eq!(
        generic_checks(&[
            "test-cases/rules/github-actions-cache-key-policy/configs/broad-hash.yml",
        ]),
        vec![
            "rust-actions-rules-native-contract",
            "rust-actions-rules-validation",
        ],
    );
}
