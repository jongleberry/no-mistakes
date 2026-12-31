use no_mistakes::impacted_checks::{generate_impacted_checks, ImpactedChecksArgs};
use std::path::{Path, PathBuf};
use std::process::Command;

fn assert_rule_dispatched(fixture: &Path, expected_rule: &str) {
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--format", "json", "--jobs", "1", "--root"])
        .arg(fixture)
        .output()
        .expect("run no-mistakes check");
    assert_eq!(
        output.status.code(),
        Some(1),
        "{}: {}",
        fixture.display(),
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let rules = report["rules"].as_array().expect("rules array");
    assert!(
        rules.iter().any(|finding| finding["rule"] == expected_rule),
        "{}: expected rule {expected_rule} in {report}",
        fixture.display()
    );
}

#[test]
fn cli_check_dispatches_extracted_playwright_and_nextjs_rules() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    assert_rule_dispatched(
        &manifest_dir.join(
            "../../test-cases/rules/nextjs-redirect-destinations/fixture/fail-default-import",
        ),
        "nextjs-redirect-destinations",
    );
    assert_rule_dispatched(
        &manifest_dir
            .join("../../test-cases/check-runner/playwright-prefer-test-id-locators/fixture"),
        "playwright-prefer-test-id-locators",
    );
}

#[test]
fn playwright_crate_edits_route_to_crate_and_contract_without_fallback() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let configured = |root: &Path| -> Vec<serde_yaml::Value> {
        let text = std::fs::read_to_string(root.join(".no-mistakes.yml")).unwrap();
        let config: serde_yaml::Value = serde_yaml::from_str(&text).unwrap();
        config["checks"]["commands"]
            .as_sequence()
            .unwrap()
            .iter()
            .filter(|check| {
                matches!(
                    check["name"].as_str(),
                    Some("rust-playwright-validation" | "rust-playwright-contract")
                )
            })
            .cloned()
            .collect()
    };
    let fixture = repo_root.join("test-cases/impacted-checks/rust-integration-validation");
    let expected = configured(&repo_root);
    assert_eq!(expected.len(), 2);
    assert_eq!(configured(&fixture), expected);

    for (file, expect_contract) in [
        (
            "crates/no-mistakes-playwright/src/nextjs_no_api_routes.rs",
            true,
        ),
        (
            "crates/no-mistakes-playwright/src/selectors/extract_app.rs",
            true,
        ),
        (
            "test-cases/ast-snippets/selectors/app-text-targets.tsx",
            false,
        ),
    ] {
        let report = generate_impacted_checks(&ImpactedChecksArgs {
            files: vec![PathBuf::from(file)],
            root: fixture.clone(),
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
        .expect("run impacted-checks");
        assert!(!report.fallback_triggered, "{file}: {report:?}");
        let names: Vec<&str> = report
            .checks
            .iter()
            .map(|check| check.name.as_str())
            .collect();
        assert!(
            names.contains(&"rust-playwright-validation"),
            "{file}: {names:?}"
        );
        if expect_contract {
            assert!(
                names.contains(&"rust-playwright-contract"),
                "{file}: {names:?}"
            );
        }
    }
}
