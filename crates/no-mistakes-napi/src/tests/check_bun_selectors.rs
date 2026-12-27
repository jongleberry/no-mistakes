use super::*;
use crate::options::test_json_arg;
use serde_json::Value;

#[test]
fn bun_rule_selectors_preserve_runner_ownership_and_diagnostics() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/integration-test-no-mocks/bun-selectors"),
    );
    for (case, findings, warnings) in [
        ("bun", 8, 0),
        ("vitest", 2, 0),
        ("empty", 0, 2),
        ("unknown", 0, 1),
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
        assert_eq!(
            report["warnings"].as_array().unwrap().len(),
            warnings,
            "{case}"
        );
        if case == "unknown" {
            assert_eq!(
                report["incomplete"][0]["message"],
                "test-no-unmocked-dynamic-imports references unknown bun project missing"
            );
        }
    }
}
