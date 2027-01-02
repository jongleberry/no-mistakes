use super::*;
use serde_json::{json, Value};

#[test]
fn check_json_reports_native_control_nesting() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/react-no-nested-buttons-and-links");
    let output = check_json_impl(crate::options::test_json_arg(
        json!({
            "root": fixture.join("fixture"),
            "config": fixture.join("configs/check.yml"),
            "includeSuppressed": true,
        })
        .to_string(),
    ))
    .unwrap();
    let report: Value = serde_json::from_str(&output).unwrap();
    let findings = report["rules"].as_array().unwrap();
    let advisories = report["advisories"].as_array().unwrap();
    assert_eq!(findings.len(), 9, "{report}");
    assert_eq!(advisories.len(), 12, "{report}");
    assert!(
        advisories
            .iter()
            .all(|advisory| advisory["target"] == "unanalyzable"),
        "{report}"
    );
    assert!(
        findings.iter().any(|finding| {
            finding["rule"] == "react-no-nested-buttons-and-links"
                && finding["file"] == "actions.tsx"
                && finding["line"] == 5
        }),
        "{report}"
    );
    let batch: Value = serde_json::from_str(
        &crate::analyze_project::analyze_project_json_impl(crate::options::test_json_arg(
            json!({
                "root": fixture.join("fixture"),
                "config": fixture.join("configs/check.yml"),
                "reports": [{ "type": "check", "includeSuppressed": true }],
            })
            .to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(batch["reports"][0]["result"], report);
    let suppressed = report["suppressed"].as_array().unwrap();
    assert_eq!(suppressed.len(), 3, "{report}");

    let reported: Value = serde_json::from_str(
        &check_json_impl(crate::options::test_json_arg(
            json!({
                "root": fixture.join("fixture"),
                "config": fixture.join("configs/unanalyzable-report.yml"),
            })
            .to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(
        reported["rules"].as_array().unwrap().len(),
        21,
        "{reported}"
    );
    assert_eq!(
        reported["rules"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|finding| finding["target"] == "unanalyzable")
            .count(),
        12,
        "{reported}"
    );
    assert!(
        reported["advisories"].as_array().unwrap().is_empty(),
        "{reported}"
    );
}

/// Imports are followed in a batch too.
#[test]
fn analyze_project_follows_shared_components_like_check() {
    let fixture = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/react-no-nested-buttons-and-links"),
    );
    let mut options = json!({
        "root": fixture.join("other-renders"),
        "config": fixture.join("configs/check.yml"),
    });
    let output = check_json_impl(crate::options::test_json_arg(options.to_string())).unwrap();
    let report: Value = serde_json::from_str(&output).unwrap();
    assert_eq!(report["rules"].as_array().unwrap().len(), 18, "{report}");
    options["reports"] = json!([{ "type": "check" }]);
    let batch: Value = serde_json::from_str(
        &crate::analyze_project::analyze_project_json_impl(crate::options::test_json_arg(
            options.to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(batch["reports"][0]["result"], report);
}

#[test]
fn rust_checks_native_control_nesting_from_supplied_files() {
    use no_mistakes::codebase::rules::{nested_controls, run_filesystem_rules_with_config};

    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/react-no-nested-buttons-and-links");
    let root = no_mistakes::codebase::ts_resolver::normalize_path(&fixture.join("fixture"));
    let config =
        no_mistakes::config::v2::load_v2_config(&root, Some(&fixture.join("configs/check.yml")))
            .unwrap();
    let files = no_mistakes::codebase::ts_source::discover_files(&root, &[]);
    let direct = nested_controls::check_with_files(&root, &config, &files).unwrap();
    let dispatched = run_filesystem_rules_with_config(&root, &config, &files).unwrap();
    assert_eq!(direct.len(), 9);
    assert_eq!(direct, dispatched);
}

#[test]
fn napi_matches_cli_for_issue_9237_cases() {
    let fixture = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/react-no-nested-buttons-and-links/issue-9237"),
    );
    for (case, expected_files) in [
        (
            "workspace",
            vec![
                "packages/compiled/src/compiled-button.tsx",
                "packages/forms/src/submit-button.tsx",
                "packages/links/src/link-button.tsx",
                "packages/ui/src/action-button.tsx",
            ],
        ),
        (
            "alias",
            vec![
                "packages/anchors/src/link-button.tsx",
                "packages/design/src/action-button.tsx",
                "packages/widgets/widget-button.tsx",
            ],
        ),
        (
            "glob",
            vec![
                "src/forms/submit-button.tsx",
                "src/lazy/lazy-button.tsx",
                "src/named/buttons.tsx",
                "src/ui/action-button.tsx",
            ],
        ),
        (
            "computed",
            vec!["src/action-button.tsx", "src/link-button.tsx"],
        ),
        (
            "dotted-module-name",
            vec![
                "src/pages/action.client.tsx",
                "src/selected-loader.tsx",
                "src/selected-loader.tsx",
            ],
        ),
        (
            "exact-alias-and-scope",
            vec![
                "packages/forms/src/submit-button.tsx",
                "packages/ui/src/action-button.tsx",
            ],
        ),
        (
            "imports-redirect",
            vec![
                "app/src/local/local-button.tsx",
                "packages/built/src/button.tsx",
                "packages/compiled/src/compiled-button.tsx",
                "packages/ui/src/action-button.tsx",
            ],
        ),
        (
            "root-package-prefix",
            vec!["packages/ui/src/action-button.tsx"],
        ),
        ("bare-scope-prefix", vec!["src/action-button.tsx"]),
        (
            "exact-and-unbuilt-wildcard",
            vec![
                "packages/ui/src/button.tsx",
                "packages/ui/src/card-button.tsx",
            ],
        ),
        (
            "exact-and-unbuilt-paths",
            vec![
                "packages/ds/src/button.tsx",
                "packages/ds/src/card-button.tsx",
            ],
        ),
        (
            "narrower-paths-alias",
            vec![
                "packages/acme-forms/widget-button.tsx",
                "packages/design/forms/submit-button.tsx",
                "packages/ui/src/action-button.tsx",
            ],
        ),
        (
            "require-condition",
            vec![
                "packages/both/src/cjs/cjs-button.tsx",
                "packages/both/src/esm/esm-button.tsx",
                "packages/ui/src/cjs/cjs-button.tsx",
            ],
        ),
        (
            "../issue-9267/exact-only-imports",
            vec!["src/ui/button.tsx"],
        ),
        (
            "../issue-9267/narrower-package-wildcards",
            vec![
                "app/src/button.tsx",
                "app/src/icons/icon-button.tsx",
                "packages/ext/src/ext-button.tsx",
                "packages/ui/src/button.tsx",
                "packages/ui/src/icons/icon-button.tsx",
            ],
        ),
        (
            "../issue-9267/catchall-rooted-prefix",
            vec!["src/plugins/plugin-button.tsx"],
        ),
        (
            "../issue-9267/narrower-alias-dir-boundary",
            vec!["src/icons/icon-button.tsx"],
        ),
        (
            "../issue-9267/unbuilt-exact-alias",
            vec![
                "packages/button/src/button.tsx",
                "packages/link/src/link-button.tsx",
            ],
        ),
        (
            "../issue-9267/unbuilt-exact-alias-clean",
            vec![
                "packages/button/src/button.tsx",
                "packages/link/src/link-button.tsx",
            ],
        ),
        (
            "../issue-9267/rooted-paths-alias",
            vec!["src/ui-kit/controls/kit-button.tsx"],
        ),
        (
            "../issue-9267/external-wildcard-with-local-imports",
            vec!["src/icons/icon-button.tsx", "src/primary-button.tsx"],
        ),
        (
            "../issue-9267/unbuilt-narrower-wildcard-clean",
            vec!["src/gen/ok-button.tsx", "src/icons/icon-button.tsx"],
        ),
        (
            "../issue-9267/unbuilt-rooted-exact-alias",
            vec!["src/components/action-button.tsx"],
        ),
        (
            "../issue-9267/unbuilt-rooted-wildcard-alias",
            vec!["src/components/action-button.tsx"],
        ),
        ("quiet-loads", vec![]),
    ] {
        let mut options = json!({
            "root": fixture.join(case),
            "config": fixture.join(case).join("check.yml"),
        });
        let output = check_json_impl(crate::options::test_json_arg(options.to_string())).unwrap();
        let report: Value = serde_json::from_str(&output).unwrap();
        let files: Vec<&str> = report["advisories"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a["file"].as_str().unwrap())
            .collect();
        assert_eq!(files, expected_files, "{case}: {report}");
        if case == "computed" {
            for advisory in report["advisories"].as_array().unwrap() {
                let message = advisory["message"].as_str().unwrap();
                assert!(
                    message.contains("tools/load-config.ts:2"),
                    "{case}: {message}"
                );
            }
        }
        options["reports"] = json!([{ "type": "check" }]);
        let batch: Value = serde_json::from_str(
            &crate::analyze_project::analyze_project_json_impl(crate::options::test_json_arg(
                options.to_string(),
            ))
            .unwrap(),
        )
        .unwrap();
        assert_eq!(batch["reports"][0]["result"], report, "{case}");
    }
}

#[test]
fn napi_interactive_descendants_matches_cli_and_rejects_invalid_option() {
    let fixture = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/react-no-nested-buttons-and-links"),
    );
    for (dir, cfg) in [
        ("interactive-examples", "configs/wrappers-and-defaults.yml"),
        (
            "interactive-examples",
            "configs/interactive-descendants.yml",
        ),
        ("interactive", "configs/wrappers-and-defaults.yml"),
        ("interactive", "configs/interactive-descendants.yml"),
        ("interactive", "configs/interactive-descendants-report.yml"),
        ("interactive", "configs/interactive-descendants-ignore.yml"),
    ] {
        let mut options = json!({
            "root": fixture.join(dir),
            "config": fixture.join(cfg),
        });
        let report: Value = serde_json::from_str(
            &check_json_impl(crate::options::test_json_arg(options.to_string())).unwrap(),
        )
        .unwrap();
        options["reports"] = json!([{ "type": "check" }]);
        let batch: Value = serde_json::from_str(
            &crate::analyze_project::analyze_project_json_impl(crate::options::test_json_arg(
                options.to_string(),
            ))
            .unwrap(),
        )
        .unwrap();
        assert_eq!(batch["reports"][0]["result"], report, "{dir} {cfg}");
        if dir == "interactive-examples" && cfg.ends_with("wrappers-and-defaults.yml") {
            assert_eq!(report["rules"], json!([]));
            assert_eq!(report["advisories"], json!([]));
        }
        if dir == "interactive-examples" && cfg.ends_with("interactive-descendants.yml") {
            assert_eq!(report["rules"].as_array().unwrap().len(), 2, "{report}");
            assert_eq!(report["advisories"], json!([]));
        }
    }
    let invalid = check_json_impl(crate::options::test_json_arg(
        json!({
            "root": fixture.join("interactive-examples"),
            "config": fixture.join("configs/interactive-descendants-invalid.yml"),
        })
        .to_string(),
    ))
    .err()
    .unwrap();
    assert!(
        invalid.to_string().contains("checkInteractiveDescendants"),
        "{invalid}"
    );
}
