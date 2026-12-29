use super::*;
use crate::options::test_json_arg;
use serde_json::Value;

#[test]
fn check_finds_retries_in_selected_factories_and_local_playwright_fixtures() {
    let base = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/rules/test-no-retries"),
    );
    let root = base.join("fixture/local-playwright");
    let config = base.join("configs/local-playwright.yml");
    let report: Value = serde_json::from_str(
        &check_json_impl(test_json_arg(
            json!({ "root": root, "config": config }).to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    let batch: Value = serde_json::from_str(
        &crate::analyze_project::analyze_project_json_impl(test_json_arg(
            json!({ "root": root, "reports": [{ "type": "check", "config": config }] }).to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(batch["reports"][0]["result"], report);
    let findings = report["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 7, "{report}");
    for (rule, file, line) in [
        ("test-no-retries", "config/browser-options.ts", 6),
        ("test-no-retries", "config/browser-options.ts", 11),
        ("test-no-retries", "tests/local.spec.ts", 7),
        ("test-no-retries", "tests/local.spec.ts", 8),
        ("playwright-no-serial", "tests/local.spec.ts", 7),
        ("playwright-no-serial", "tests/local.spec.ts", 8),
        ("playwright-no-serial", "tests/local.spec.ts", 19),
    ] {
        assert!(
            findings.iter().any(|finding| {
                finding["rule"] == rule && finding["file"] == file && finding["line"] == line
            }),
            "missing {rule} at {file}:{line}: {report}"
        );
    }
}

#[test]
fn batched_check_preserves_test_reliability_and_playwright_selector_findings() {
    let base = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/rules/test-no-retries"),
    );
    let root = base.join("fixture/report");
    let mixed = base.join("configs/mixed.yml");
    let selectors_only = base.join("configs/selectors-only.yml");

    let check = |config| -> Value {
        serde_json::from_str(
            &check_json_impl(test_json_arg(
                json!({ "root": root, "config": config }).to_string(),
            ))
            .unwrap(),
        )
        .unwrap()
    };
    let mixed_check = check(&mixed);
    let selectors_check = check(&selectors_only);
    let mixed_findings = mixed_check["rules"].as_array().unwrap();
    for (rule, file, target) in [
        (
            "test-no-retries",
            "config/unit.config.ts",
            "Vitest test.retry",
        ),
        (
            "test-no-retries",
            "playwright.config.ts",
            "Playwright retries",
        ),
        (
            "playwright-no-serial",
            "playwright.config.ts",
            "Playwright workers: 1",
        ),
    ] {
        assert!(
            mixed_findings.iter().any(|finding| {
                finding["rule"] == rule && finding["file"] == file && finding["target"] == target
            }),
            "missing {rule} in {file} for {target}: {mixed_check}"
        );
    }
    let selectors = selectors_check["rules"].as_array().unwrap();
    assert_eq!(selectors.len(), 2, "{selectors_check}");
    assert!(selectors
        .iter()
        .all(|finding| finding["rule"] == "playwright-unique-test-ids"));
    assert_eq!(
        mixed_findings
            .iter()
            .filter(|finding| finding["rule"] == "playwright-unique-test-ids")
            .collect::<Vec<_>>(),
        selectors.iter().collect::<Vec<_>>()
    );

    let playwright: Value = serde_json::from_str(
        &playwright_check_json_impl(test_json_arg(
            json!({ "root": root, "config": mixed, "assertUniqueTestIds": true }).to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    let batch: Value = serde_json::from_str(
        &crate::analyze_project::analyze_project_json_impl(test_json_arg(
            json!({ "root": root, "reports": [
                { "type": "check", "config": mixed },
                { "type": "check", "config": selectors_only },
                { "type": "playwrightCheck", "config": mixed, "assertUniqueTestIds": true },
            ] })
            .to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(batch["reports"].as_array().unwrap().len(), 3);
    assert_eq!(batch["reports"][0]["result"], mixed_check);
    assert_eq!(batch["reports"][1]["result"], selectors_check);
    assert_eq!(batch["reports"][2]["result"], playwright);
}

#[test]
fn check_follows_delegated_wrappers_and_reports_unprovable_bindings() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-reliability/wrapped-coverage"),
    );
    let report: Value = serde_json::from_str(
        &check_json_impl(test_json_arg(json!({ "root": root }).to_string())).unwrap(),
    )
    .unwrap();
    let findings = report["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 3, "{report}");
    let incomplete = report["incomplete"].as_array().unwrap();
    assert_eq!(incomplete.len(), 12, "{report}");
}

#[test]
fn bun_rule_selectors_preserve_runner_ownership_and_diagnostics() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/integration-test-no-mocks/bun-selectors"),
    );
    for (case, findings) in [
        ("bun", 8),
        ("both", 9),
        ("vitest", 2),
        ("excluded", 0),
        ("empty", 0),
        ("unknown", 0),
    ] {
        let config = root.join(format!("{case}.yml"));
        let report: Value = serde_json::from_str(
            &check_json_impl(test_json_arg(
                json!({ "root": root, "config": config }).to_string(),
            ))
            .unwrap(),
        )
        .unwrap();
        let batch: Value = serde_json::from_str(
            &crate::analyze_project::analyze_project_json_impl(test_json_arg(
                json!({ "root": root, "reports": [{ "type": "check", "config": config }] })
                    .to_string(),
            ))
            .unwrap(),
        )
        .unwrap();
        assert_eq!(batch["reports"][0]["result"], report);
        assert_eq!(
            report["rules"].as_array().unwrap().len(),
            findings,
            "{case}"
        );
        let mut expected = vec![
            "tests.bun.projects.empty.include[0]: `missing/**` matches no visible files. Check the pattern if you expected a match.",
            "tests.vitest.projects.empty.include[0]: `missing/**` matches no visible files in Vitest test planning. Check the pattern if you expected a match.",
        ];
        if case == "excluded" {
            expected.extend([
                "integration-test-no-mocks: tests.bun project unit matches no files. Check tests.bun.projects.unit.include and exclude.",
                "integration-test-no-mocks: tests.vitest project unit matches no files. Check tests.vitest.projects.unit.include and exclude.",
                "test-no-unmocked-dynamic-imports: tests.bun project unit matches no files. Check tests.bun.projects.unit.include and exclude.",
                "test-no-unmocked-dynamic-imports: tests.vitest project unit matches no files. Check tests.vitest.projects.unit.include and exclude.",
            ]);
            expected.sort_unstable();
        }
        if case == "unknown" {
            expected.push(
                "unknown.yml:16: rules[0] (integration-test-no-mocks) names the bun project `missing`, which is not in `tests.bun.projects` or in a bun config that could be read, so it selects no files; fix the name or declare the project",
            );
            assert_eq!(
                report["incomplete"][0]["message"],
                "test-no-unmocked-dynamic-imports references unknown bun project missing"
            );
        }
        let mut warnings: Vec<String> = serde_json::from_value(report["warnings"].clone()).unwrap();
        warnings.sort();
        assert_eq!(warnings, expected, "{case}");
    }
}

#[test]
fn bun_retry_project_selection_matches_batched_check() {
    let base = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/rules/test-no-retries"),
    );
    let root = base.join("fixture/bun");
    let config = base.join("configs/bun-project.yml");
    let report: Value = serde_json::from_str(
        &check_json_impl(test_json_arg(
            json!({ "root": root, "config": config }).to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    let batch: Value = serde_json::from_str(
        &crate::analyze_project::analyze_project_json_impl(test_json_arg(
            json!({ "root": root, "reports": [{ "type": "check", "config": config }] }).to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(batch["reports"][0]["result"], report);
    assert_eq!(report["rules"].as_array().unwrap().len(), 2, "{report}");
    assert_eq!(report["rules"][0]["file"], "bunfig.toml");
    assert_eq!(report["rules"][1]["file"], "packages/above/bunfig.toml");
    assert_eq!(report["rules"][0]["line"], 2);
    assert_eq!(report["rules"][1]["line"], 2);
}
