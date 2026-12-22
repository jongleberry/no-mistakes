#[test]
fn tests_plan_json_plans_cargo_workspace_modules_and_fallbacks() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/test-plan/cargo-workspace-plan/fixture"),
    );

    let narrow_output = tests_plan_json_impl(crate::options::test_json_arg(
        json!({
            "framework": "cargo",
            "root": root,
            "changedFiles": ["crates/core/src/alpha.rs", "crates/core/src/beta.rs"]
        })
        .to_string(),
    ))
    .unwrap();
    let narrow: serde_json::Value = serde_json::from_str(&narrow_output).unwrap();
    assert_eq!(narrow["fallback_triggered"], false, "{narrow:#}");
    assert_eq!(
        narrow["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["test_file"].as_str().unwrap())
            .collect::<Vec<_>>(),
        vec![
            "crates/app/tests/sub_a.rs",
            "crates/app/tests/sub_b.rs",
            "crates/core/src/alpha.rs",
            "crates/core/src/beta/tests.rs",
        ]
    );
    let exec_targets = narrow["execution_targets"].as_array().unwrap();
    assert_eq!(exec_targets.len(), 2, "{narrow:#}");
    assert_eq!(
        exec_targets[0]["base_command"],
        serde_json::json!(["cargo", "nextest", "run"])
    );
    assert!(
        exec_targets
            .iter()
            .any(|t| t["project"] == "core"
                && t["runner_args"]
                    == serde_json::json!([
                        "--manifest-path",
                        "crates/core/Cargo.toml",
                        "-p",
                        "core",
                        "--lib",
                        "-E",
                        "test(/^(?:alpha::tests|beta::tests)::/)"
                    ])),
        "{exec_targets:#?}"
    );

    let fallback_input = json!({
        "framework": "cargo",
        "root": root,
        "changedFiles": ["crates/core/src/exported_macros.rs"]
    });
    let fallback_output = tests_plan_json_impl(crate::options::test_json_arg(
        fallback_input.clone().to_string(),
    ))
    .unwrap();
    let fallback: serde_json::Value = serde_json::from_str(&fallback_output).unwrap();
    assert_eq!(fallback["fallback_triggered"], true, "{fallback:#}");
    assert!(fallback["fallback_reason"].as_str().is_some(), "{fallback:#}");
    let cli_args = crate::cli_parity::build_plan_args(serde_json::from_value(fallback_input).unwrap())
        .unwrap();
    let cli_plan = serde_json::to_value(no_mistakes::tests::plan::generate_plan(&cli_args).unwrap())
        .unwrap();
    assert_eq!(fallback, cli_plan, "cargo plan Node API parity");
    assert!(
        !fallback["execution_targets"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["runner_args"]
                .as_array()
                .unwrap()
                .iter()
                .any(|a| a == "-E")),
        "fallback execution_targets must be unfiltered: {fallback:#}"
    );
}

#[test]
fn cargo_live_why_matches_saved_paths_and_rejects_conflicts() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/test-plan/cargo-why");
    for (changed, saved) in [
        ("src/lib.rs", "cargo-why-lib.rs.json"),
        ("Cargo.toml", "cargo-why-Cargo.toml.json"),
    ] {
        let mut options =
            json!({"root":root,"test":"tests/probe.rs","changed":changed,"framework":"cargo"});
        let live = tests_why_json_impl(options.clone()).unwrap();
        options["plan"] = json!(root.parent().unwrap().join(saved));
        assert!(tests_why_json_impl(options.clone()).is_err());
        options.as_object_mut().unwrap().remove("framework");
        assert_eq!(live, tests_why_json_impl(options).unwrap());
    }
    assert!(tests_why_json_impl(json!({"test":"tests/probe.rs","framework":"unknown"})).is_err());
}
