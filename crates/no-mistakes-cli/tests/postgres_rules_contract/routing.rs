use no_mistakes::impacted_checks::{generate_impacted_checks, ImpactedChecksArgs};
use std::path::{Path, PathBuf};

fn fixture_cargo_checks(root: &Path, files: &[&str]) -> Vec<String> {
    let report = generate_impacted_checks(&ImpactedChecksArgs {
        files: files.iter().map(PathBuf::from).collect(),
        root: root.to_path_buf(),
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
        full_warning_files: false,
        diagnose_empty: false,
        configuration: None,
    })
    .unwrap();
    assert!(!report.fallback_triggered, "{files:?}");
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let mut names: Vec<String> = report
        .checks
        .into_iter()
        .filter(|check| check.command.first().map(String::as_str) == Some("cargo"))
        .map(|check| check.name)
        .collect();
    names.sort();
    names
}

#[test]
fn crate_and_contract_routing_stays_focused_on_saved_fixture_workspace() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/impacted-checks/crate-contract-routing");

    for file in [
        "crates/sample-rules/src/scan.rs",
        "test-cases/rules/rule-a/fixture/fail/schema.json",
    ] {
        assert_eq!(
            fixture_cargo_checks(&root, &[file]),
            vec!["rust-crate-contract", "rust-crate-validation"],
            "{file}",
        );
    }

    assert_eq!(
        fixture_cargo_checks(&root, &["test-cases/rules/rule-a/fixture/pass/schema.json"]),
        vec!["rust-crate-validation"],
    );

    for file in [
        "crates/app/tests/sample_rules_contract.rs",
        "test-cases/rules/rule-a/fixture/fail-stale-allow/schema.json",
    ] {
        assert_eq!(
            fixture_cargo_checks(&root, &[file]),
            vec!["rust-crate-contract"],
            "{file}",
        );
    }

    assert_eq!(
        fixture_cargo_checks(&root, &["crates/app/src/rules/adapter.rs"]),
        vec!["rust-architecture-validation", "rust-crate-contract"],
    );

    assert_eq!(
        fixture_cargo_checks(&root, &["fixtures/shared/schema.json"]),
        vec![
            "rust-crate-validation",
            "rust-shared-contract",
            "rust-shared-validation",
        ],
    );

    assert_eq!(
        fixture_cargo_checks(&root, &["crates/app/tests/other_integration.rs"]),
        vec!["rust-integration-validation"],
    );

    assert_eq!(
        fixture_cargo_checks(
            &root,
            &["Cargo.toml", "crates/app/tests/other_integration.rs"]
        ),
        vec!["rust-workspace-validation"],
    );
}
