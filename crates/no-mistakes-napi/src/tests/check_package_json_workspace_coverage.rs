// no-mistakes-disable-file test-correspondence: N-API parity test for package-json-workspace-coverage under src/tests/
use super::*;

#[test]
fn package_json_workspace_coverage_async_check_matches_cli() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/package-json-workspace-coverage");
    for (fixture, config_name, expected_rules, expected_advisories) in [
        ("invalid-package-json", "require-named.yml", 3, 0),
        ("invalid-package-json", "require-named-advise.yml", 2, 1),
        ("invalid-package-json-uncovered", "require-named.yml", 2, 0),
        (
            "invalid-package-json-uncovered",
            "require-named-advise.yml",
            1,
            1,
        ),
        (
            "invalid-package-json-uncovered",
            "require-named-ignore.yml",
            1,
            0,
        ),
        (
            "invalid-package-json-uncovered",
            "require-named-with-message.yml",
            2,
            0,
        ),
    ] {
        let root = base.join(fixture).canonicalize().unwrap();
        let config = base.join("configs").join(config_name);
        let mut options = json!({"root": root, "config": config});
        let native: serde_json::Value = serde_json::from_str(
            &check_json_impl(crate::options::test_json_arg(options.to_string())).unwrap(),
        )
        .unwrap();
        let cli = no_mistakes::check_runner::run_all_with_options(
            root.clone(),
            Some(config),
            None,
            false,
            false,
            no_mistakes::check_runner::AnalysisOptions::default(),
        )
        .unwrap();
        assert_eq!(
            cli.rules.len(),
            expected_rules,
            "{fixture}/{config_name}: {:?}",
            cli.rules
        );
        assert_eq!(
            cli.advisories.len(),
            expected_advisories,
            "{fixture}/{config_name}: {:?}",
            cli.advisories
        );
        if config_name == "require-named-with-message.yml" {
            for finding in &cli.rules {
                assert!(
                    finding
                        .message
                        .starts_with("Custom workspace coverage guidance."),
                    "{}",
                    finding.message
                );
                assert_ne!(finding.message, "Custom workspace coverage guidance.");
                assert!(
                    finding.message.contains("package directory is not covered")
                        || finding.message.contains("cannot be parsed as JSON"),
                    "{}",
                    finding.message
                );
            }
        }
        assert_eq!(native, no_mistakes::check_runner::json_value(&cli));

        options["reports"] = json!([{"type": "check"}]);
        let batched: serde_json::Value = serde_json::from_str(
            &crate::analyze_project::analyze_project_json_impl(crate::options::test_json_arg(
                options.to_string(),
            ))
            .unwrap(),
        )
        .unwrap();
        assert_eq!(batched["reports"][0]["result"], native);
    }

    let broken_root = base
        .join("broken-root-with-other-rule")
        .canonicalize()
        .unwrap();
    let broken_config = base.join("configs/broken-root-with-other-rule.yml");
    let mut options = json!({"root": broken_root, "config": broken_config});
    let native: serde_json::Value = serde_json::from_str(
        &check_json_impl(crate::options::test_json_arg(options.to_string())).unwrap(),
    )
    .unwrap();
    assert_eq!(native["rules"].as_array().unwrap().len(), 1, "{native}");
    assert_eq!(
        native["rules"][0]["rule"], "package-json-required-fields",
        "{native}"
    );
    assert_eq!(
        native["incomplete"][0]["consumer"], "package-json-workspace-coverage",
        "{native}"
    );
    options["reports"] = json!([{"type": "check"}]);
    let batched: serde_json::Value = serde_json::from_str(
        &crate::analyze_project::analyze_project_json_impl(crate::options::test_json_arg(
            options.to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(batched["reports"][0]["result"], native);
}
