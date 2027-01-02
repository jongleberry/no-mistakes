#[test]
fn playwright_missing_project_parity_across_tests_plan_impacted_checks_and_analyze_project() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/playwright-missing-project");

    let run_all = |sub: &str, config: Option<&str>, changed: &[&str]| {
        let root = base.join(sub);
        let mut plan_opts = json!({
            "root": root,
            "framework": "playwright",
            "changedFiles": changed,
            "fullSuiteThreshold": "off",
        });
        let mut impacted_opts = json!({
            "root": root,
            "changedFiles": changed,
        });
        let mut plan_report = json!({
            "type": "testsPlan",
            "framework": "playwright",
            "changedFiles": changed,
            "fullSuiteThreshold": "off",
        });
        let mut impacted_report = json!({
            "type": "impactedChecks",
            "changedFiles": changed,
        });
        if let Some(cfg) = config {
            for obj in [
                &mut plan_opts,
                &mut impacted_opts,
                &mut plan_report,
                &mut impacted_report,
            ] {
                obj["config"] = json!(cfg);
            }
        }
        let plan: serde_json::Value =
            serde_json::from_str(&tests_plan_json_impl(plan_opts).unwrap()).unwrap();
        let impacted: serde_json::Value =
            serde_json::from_str(&impacted_checks_json_impl(impacted_opts).unwrap()).unwrap();
        let batch: serde_json::Value = serde_json::from_str(
            &crate::analyze_project::analyze_project_json_impl(json!({
                "root": root,
                "config": config,
                "reports": [plan_report, impacted_report],
            }))
            .unwrap(),
        )
        .unwrap();
        let batch_plan = batch["reports"][0]["result"].clone();
        let batch_impacted = batch["reports"][1]["result"].clone();
        assert_eq!(
            batch_plan["warnings"], plan["warnings"],
            "{sub}: {batch_plan}"
        );
        assert_eq!(
            batch_impacted["warnings"], impacted["warnings"],
            "{sub}: {batch_impacted}"
        );
        assert_eq!(
            batch_plan["selected_tests"], plan["selected_tests"],
            "{sub}: {batch_plan}"
        );
        assert_eq!(
            batch_impacted["checks"], impacted["checks"],
            "{sub}: {batch_impacted}"
        );
        (plan, impacted)
    };

    let (repro_plan, repro_impacted) = run_all("repro", None, &["spec/basic.spec.ts"]);
    assert_eq!(repro_plan["fallback_triggered"], false);
    assert_eq!(repro_impacted["fallback_triggered"], false);
    assert!(repro_plan.get("incomplete").is_none());
    let pw_warnings = |v: &serde_json::Value| {
        v["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|w| w["type"] == "playwright-project-missing")
            .cloned()
            .collect::<Vec<_>>()
    };
    let plan_w = pw_warnings(&repro_plan);
    let impacted_w = pw_warnings(&repro_impacted);
    assert_eq!(plan_w.len(), 1, "{repro_plan}");
    assert_eq!(plan_w, impacted_w);
    assert_eq!(plan_w[0]["file"], "playwright.config.ts");

    let (dyn_plan, dyn_impacted) =
        run_all("dynamic-list", Some("env.yml"), &["spec/basic.spec.ts"]);
    assert!(pw_warnings(&dyn_plan).is_empty(), "{dyn_plan}");
    assert!(pw_warnings(&dyn_impacted).is_empty(), "{dyn_impacted}");

    let (multi_plan, multi_impacted) = run_all(
        "several-configs",
        None,
        &["spec/basic.spec.ts", "spec/second.spec.ts"],
    );
    let multi_w = pw_warnings(&multi_plan);
    assert_eq!(multi_w.len(), 1, "{multi_plan}");
    assert_eq!(multi_w, pw_warnings(&multi_impacted));
    assert_eq!(multi_w[0]["file"], ".no-mistakes.yml");
    let msg = multi_w[0]["message"].as_str().unwrap();
    assert!(msg.contains("playwright.a.config.ts"), "{msg}");
    assert!(msg.contains("playwright.b.config.ts"), "{msg}");

    let (other_plan, other_impacted) = run_all("other-config", None, &["spec/basic.spec.ts"]);
    assert!(pw_warnings(&other_plan).is_empty(), "{other_plan}");
    assert!(pw_warnings(&other_impacted).is_empty(), "{other_impacted}");
}
