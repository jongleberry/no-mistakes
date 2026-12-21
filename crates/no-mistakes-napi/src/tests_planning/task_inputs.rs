#[test]
fn turbo_and_nx_task_inputs_match_between_cli_and_napi() {
    let cases = [
        ("turbo-task-inputs", None, "shared/global.env"),
        ("turbo-task-inputs", None, "apps/alpha/assets/schema.txt"),
        ("turbo-task-inputs", None, "apps/alpha/README.md"),
        ("turbo-task-inputs", None, "unrelated/readme.txt"),
        ("turbo-task-inputs", Some("configs/disabled.yml"), "shared/global.env"),
        ("turbo-task-inputs", Some("configs/unanalyzable.yml"), "apps/alpha/assets/schema.txt"),
        ("nx-task-inputs", None, "shared/global-nx.json"),
        ("nx-task-inputs", None, "shared/test-defaults.json"),
        ("nx-task-inputs", None, "apps/alpha/assets/banner.txt"),
        ("nx-task-inputs", None, "apps/alpha/README.md"),
        ("nx-task-inputs", None, "unrelated/other.txt"),
        ("nx-task-inputs", Some("configs/disabled.yml"), "shared/global-nx.json"),
        ("nx-task-inputs", Some("configs/unanalyzable.yml"), "apps/alpha/assets/banner.txt"),
    ];

    for (fixture, config_rel, changed) in cases {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan")
            .join(fixture);
        let config_path = config_rel.map(|rel| root.join(rel));

        // Compare `tests plan vitest` between Rust CLI entrypoint and N-API JSON binding.
        let mut plan_opts = serde_json::json!({
            "framework": "vitest",
            "root": root,
            "changedFiles": [changed]
        });
        if let Some(cfg) = &config_path {
            plan_opts["config"] = serde_json::json!(cfg);
        }
        let napi_plan: serde_json::Value = serde_json::from_str(
            &tests_plan_json_impl(crate::options::test_json_arg(plan_opts.to_string())).unwrap(),
        )
        .unwrap();

        let cli_plan_args =
            crate::cli_parity::build_plan_args(serde_json::from_value(plan_opts).unwrap())
                .unwrap();
        let cli_plan = serde_json::to_value(
            no_mistakes::tests::plan::generate_plan(&cli_plan_args).unwrap(),
        )
        .unwrap();
        assert_eq!(
            napi_plan, cli_plan,
            "tests plan parity mismatch for {fixture} ({config_rel:?}) changed={changed}"
        );

        // Compare `impacted-checks` between Rust CLI entrypoint and N-API JSON binding.
        let mut impacted_opts = serde_json::json!({
            "root": root,
            "changedFiles": [changed]
        });
        if let Some(cfg) = &config_path {
            impacted_opts["config"] = serde_json::json!(cfg);
        }
        let napi_impacted: serde_json::Value = serde_json::from_str(
            &crate::impacted_checks_json_impl(crate::options::test_json_arg(
                impacted_opts.to_string(),
            ))
            .unwrap(),
        )
        .unwrap();

        let cli_impacted_args = crate::cli_parity::build_impacted_checks_args(
            serde_json::from_value(impacted_opts).unwrap(),
        )
        .unwrap();
        let cli_impacted = serde_json::to_value(
            no_mistakes::impacted_checks::generate_impacted_checks(&cli_impacted_args).unwrap(),
        )
        .unwrap();
        assert_eq!(
            napi_impacted, cli_impacted,
            "impacted-checks parity mismatch for {fixture} ({config_rel:?}) changed={changed}"
        );
    }
}
