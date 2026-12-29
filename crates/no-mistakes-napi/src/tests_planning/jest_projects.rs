#[test]
fn tests_plan_napi_models_jest_projects_setups_ignores_and_mappers() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/jest-projects-ownership");

    let run = |changed: &str| -> serde_json::Value {
        let output = tests_plan_json_impl(crate::options::test_json_arg(
            json!({
                "fullSuiteThreshold": "off",
                "framework": "jest",
                "root": root,
                "changedFiles": [changed],
            })
            .to_string(),
        ))
        .unwrap();
        serde_json::from_str(&output).unwrap()
    };
    let files = |plan: &serde_json::Value| -> Vec<String> {
        plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["test_file"].as_str().unwrap().to_string())
            .collect()
    };

    let alpha = run("packages/alpha/setup/env-helper.ts");
    assert_eq!(files(&alpha), vec!["packages/alpha/src/alpha.test.ts"]);
    assert_eq!(alpha["fallback_triggered"], false, "{alpha:#}");

    let beta = run("packages/beta/setup/beta-setup.ts");
    assert_eq!(files(&beta), vec!["packages/beta/src/beta.test.ts"]);

    let gamma = run("packages/gamma/setup/gamma-setup.ts");
    assert_eq!(files(&gamma), vec!["packages/gamma/tests/gamma.test.ts"]);

    let global = run("shared/global-helper.ts");
    assert_eq!(
        files(&global),
        vec![
            "packages/alpha/src/alpha.test.ts",
            "packages/beta/src/beta.test.ts",
            "packages/gamma/tests/gamma.test.ts",
        ]
    );

    let alpha_alias = run("packages/alpha/src/aliased/token.ts");
    assert_eq!(
        files(&alpha_alias),
        vec!["packages/alpha/src/alpha.test.ts"]
    );

    let beta_alias = run("packages/beta/lib/helper.ts");
    assert_eq!(files(&beta_alias), vec!["packages/beta/src/beta.test.ts"]);

    // An entry that names the root, and a package folder without a Jest config.
    for (case, changed, expected) in [
        ("root-project", "src/sum.js", "src/sum.test.js"),
        ("package-folders", "packages/a/sum.js", "packages/a/sum.test.js"),
    ] {
        let forms = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/jest-project-forms")
            .join(case);
        let output = tests_plan_json_impl(crate::options::test_json_arg(
            json!({ "fullSuiteThreshold": "off", "framework": "jest", "root": forms, "changedFiles": [changed] }).to_string(),
        ))
        .unwrap();
        let plan: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert_eq!(files(&plan), vec![expected], "{plan:#}");
        assert_eq!(plan["warnings"], json!([]), "{plan:#}");
    }

    // Verify dynamic Jest setup emits warning and owner-scoped fallback in N-API too.
    let dynamic_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/jest-projects-dynamic");
    let dynamic_output = tests_plan_json_impl(crate::options::test_json_arg(
        json!({
            "fullSuiteThreshold": "off",
            "framework": "jest",
            "root": dynamic_root,
            "changedFiles": ["jest.config.js"],
        })
        .to_string(),
    ))
    .unwrap();
    let dynamic_plan: serde_json::Value = serde_json::from_str(&dynamic_output).unwrap();
    assert_eq!(dynamic_plan["fallback_triggered"], true, "{dynamic_plan:#}");
    assert!(dynamic_plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|warning| warning["type"] == "jest-setup-dynamic"));
}
