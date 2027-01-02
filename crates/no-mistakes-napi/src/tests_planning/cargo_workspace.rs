#[test]
fn tests_plan_json_plans_cargo_workspace_modules_and_fallbacks() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/test-plan/cargo-workspace-plan/fixture"),
    );

    let narrow_output = tests_plan_json_impl(crate::options::test_json_arg(
        json!({
            "fullSuiteThreshold": "off",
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
        exec_targets.iter().any(|t| t["project"] == "core"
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

    let fallback_output = tests_plan_json_impl(crate::options::test_json_arg(
        json!({
            "fullSuiteThreshold": "off",
            "framework": "cargo",
            "root": root,
            "changedFiles": ["crates/core/src/exported_macros.rs"]
        })
        .to_string(),
    ))
    .unwrap();
    let fallback: serde_json::Value = serde_json::from_str(&fallback_output).unwrap();
    assert_eq!(fallback["fallback_triggered"], true, "{fallback:#}");
    assert!(
        fallback["fallback_reason"].as_str().is_some(),
        "{fallback:#}"
    );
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

#[test]
fn cargo_bench_only_plans_and_impacted_checks_preserve_exceptions() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/test-plan/cargo-bench-plan");
    let bench_only = no_mistakes::codebase::ts_resolver::normalize_path(&base.join("bench-only"));
    let plan: serde_json::Value = serde_json::from_str(
        &tests_plan_json_impl(crate::options::test_json_arg(
            json!({
                "fullSuiteThreshold": "off",
                "framework": "cargo",
                "root": bench_only,
                "changedFiles": ["cli/benches/check_timeout.rs"]
            })
            .to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(plan["fallback_triggered"], false, "{plan:#}");
    assert_eq!(plan["selected_tests"], json!([]), "{plan:#}");
    assert_eq!(
        plan["changed_files"],
        json!(["cli/benches/check_timeout.rs"])
    );
    assert!(
        plan["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["type"] == "cargo-bench-skipped"
                && w["file"] == "cli/benches/check_timeout.rs"),
        "{plan:#}"
    );

    let clippy: serde_json::Value = serde_json::from_str(
        &crate::impacted_checks_json_impl(crate::options::test_json_arg(
            json!({
                "root": bench_only,
                "config": "all-targets.yml",
                "changedFiles": ["app/custom/perf.rs"]
            })
            .to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(clippy["fallback_triggered"], false, "{clippy:#}");
    assert!(clippy["checks"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["name"] == "cargo-clippy-all-targets"));
    assert!(clippy["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["type"] == "cargo-bench-skipped" && w["file"] == "app/custom/perf.rs"));

    for (fixture, changed, expect_fallback, expect_skip) in [
        ("bench-shared", "app/benches/path_shared.rs", false, false),
        ("bench-shared", "app/benches/only_bench.rs", false, true),
        ("bench-test-true", "benches/fast.rs", true, false),
        ("bench-bad-manifest", "broken/benches/perf.rs", true, false),
    ] {
        let root = no_mistakes::codebase::ts_resolver::normalize_path(&base.join(fixture));
        let out: serde_json::Value = serde_json::from_str(
            &tests_plan_json_impl(crate::options::test_json_arg(
                json!({
                    "fullSuiteThreshold": "off",
                    "framework": "cargo",
                    "root": root,
                    "changedFiles": [changed]
                })
                .to_string(),
            ))
            .unwrap(),
        )
        .unwrap();
        assert_eq!(
            out["fallback_triggered"], expect_fallback,
            "{fixture}/{changed}: {out:#}"
        );
        let skipped = out["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["type"] == "cargo-bench-skipped" && w["file"] == changed);
        assert_eq!(skipped, expect_skip, "{fixture}/{changed}: {out:#}");
    }
}
