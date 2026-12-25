// no-mistakes-disable-file test-correspondence: N-API parity test for package-json-workspace-coverage under src/tests/
use super::*;

#[test]
fn package_json_workspace_coverage_async_check_matches_cli() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/package-json-workspace-coverage/invalid-package-json")
        .canonicalize()
        .unwrap();
    for (config_name, expected_rules, expected_advisories) in [
        ("require-named.yml", 2, 0),
        ("require-named-advise.yml", 1, 1),
    ] {
        let config = root.join("../configs").join(config_name);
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
            "{config_name}: {:?}",
            cli.rules
        );
        assert_eq!(
            cli.advisories.len(),
            expected_advisories,
            "{config_name}: {:?}",
            cli.advisories
        );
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
}
