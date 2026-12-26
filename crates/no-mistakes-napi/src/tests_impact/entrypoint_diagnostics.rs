#[test]
fn planning_entrypoint_diagnostics_match_batched_reports() {
    let root = fixture_root("tests-impact-diff");
    for name in ["testsPlan", "testsImpact"] {
        for entrypoints in [
            json!([{"file":"unrelated.mts","symbol":"orphan"}]),
            json!([{"file":"unrelated.mts","symbol":"orphna"}, "typo.mts", "c.mts"]),
        ] {
            let options = json!({"root":root, "includeSymbols":true, "entrypoints":entrypoints});
            let direct = if name == "testsPlan" {
                tests_plan_json_impl(options)
            } else {
                tests_impact_json_impl(options)
            }
            .unwrap();
            let plan: serde_json::Value = serde_json::from_str(&direct).unwrap();
            let batch = crate::analyze_project::analyze_project_json_impl(json!({
                "root":root,
                "reports":[{"type":name,"includeSymbols":true,"entrypoints":entrypoints}]
            }))
            .unwrap();
            let reports: serde_json::Value = serde_json::from_str(&batch).unwrap();
            assert_eq!(reports["reports"][0]["result"], plan, "{name}");
            if entrypoints.as_array().unwrap().len() == 1 {
                assert_eq!(plan["warnings"], json!([]), "{name}");
                assert_eq!(plan["selected_tests"], json!([]), "{name}");
            } else {
                let warnings = plan["warnings"].to_string();
                assert!(
                    warnings.contains("orphna") && warnings.contains("typo.mts"),
                    "{plan}"
                );
                assert!(
                    plan["selected_tests"].to_string().contains("a.test.mts"),
                    "{plan}"
                );
            }
        }
    }
}

#[test]
fn planning_entrypoint_diagnostics_name_unsupported_framework_symbols() {
    let root = fixture_root("tests-impact-diff");
    let report = json!({
        "type":"testsPlan", "framework":"vitest", "includeSymbols":true,
        "entrypoints":[{"file":"unrelated.mts","symbol":"orphna"}]
    });
    let batch = crate::analyze_project::analyze_project_json_impl(json!({
        "root":root, "reports":[report]
    }))
    .unwrap();
    let reports: serde_json::Value = serde_json::from_str(&batch).unwrap();
    let warning = &reports["reports"][0]["result"]["warnings"][0];
    assert_eq!(
        warning["type"], "unsupported-entrypoint-symbol",
        "{reports}"
    );
    assert!(warning["message"]
        .as_str()
        .unwrap()
        .contains("unrelated.mts#orphna"));
}

#[test]
fn planning_live_why_names_missing_inputs_alone_and_in_batch() {
    let root = fixture_root("tests-impact-diff");
    for (test, changed, missing) in [
        ("a.test.mts", "unrelated.mts", None),
        ("a.test.mts", "typo.mts", Some("typo.mts")),
        ("typo.test.mts", "c.mts", Some("typo.test.mts")),
    ] {
        let direct = tests_why_json_impl(json!({"root":root,"test":test,"changed":changed}));
        let batch = crate::analyze_project::analyze_project_json_impl(json!({
            "root":root,"reports":[{"type":"testsWhy","test":test,"changed":changed}]
        }));
        if let Some(file) = missing {
            for result in [direct, batch] {
                let error = result.unwrap_err().to_string();
                assert!(
                    error.contains(file) && error.contains("not a file:"),
                    "{error}"
                );
            }
        } else {
            assert_eq!(direct.unwrap().trim(), "{}");
            let reports: serde_json::Value = serde_json::from_str(&batch.unwrap()).unwrap();
            assert_eq!(reports["reports"][0]["result"], json!({}));
        }
    }
}
