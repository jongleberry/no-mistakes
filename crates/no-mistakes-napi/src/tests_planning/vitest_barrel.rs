
fn selected_for_changed_files(changed_files: &[&str]) -> Vec<String> {
    let plan = tests_plan_json_impl(crate::options::test_json_arg(
        json!({
            "root": fixture_root("vitest-barrel-initialization"),
            "framework": "vitest",
            "environment": "pullRequest",
            "changedFiles": changed_files
        })
        .to_string(),
    ))
    .unwrap();
    let plan: serde_json::Value = serde_json::from_str(&plan).unwrap();
    assert_eq!(plan["fallback_triggered"], false);
    plan["groups"][0]["selected"]
        .as_array()
        .unwrap()
        .iter()
        .map(|path| path.as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn tests_plan_json_preserves_vitest_runtime_paths_through_barrels() {
    let plan = tests_plan_json_impl(crate::options::test_json_arg(
        json!({
            "root": fixture_root("vitest-barrel-initialization"),
            "framework": "vitest",
            "environment": "pullRequest",
            "changedFiles": [
                "packages/lamp/boot.ts",
                "packages/lamp/boot.cjs",
                "packages/lamp/boot.mjs",
                "packages/lamp/install.ts",
                "src/config.json",
                "src/local-boot.ts",
                "src/local-required.cjs",
                "src/range.json",
                "src/scale.json",
                "src/setting.txt",
                "src/swatches.ts"
            ]
        })
        .to_string(),
    ))
    .unwrap();
    let plan: serde_json::Value = serde_json::from_str(&plan).unwrap();
    assert_eq!(plan["fallback_triggered"], false);
    assert_eq!(
        plan["groups"][0]["selected"],
        json!([
            "tests/active.test.ts",
            "tests/asset.test.ts",
            "tests/both-dual-label.test.ts",
            "tests/chained.test.ts",
            "tests/immediate.test.ts",
            "tests/import-dual-label.test.ts",
            "tests/inline.test.ts",
            "tests/invoked.test.ts",
            "tests/lazy.test.ts",
            "tests/load.test.ts",
            "tests/local-await.test.ts",
            "tests/local-loaders.test.ts",
            "tests/local-require.test.ts",
            "tests/meter.test.ts",
            "tests/registered.test.ts",
            "tests/require-dual-label.test.ts",
            "tests/resource.test.ts",
            "tests/standby.test.ts",
            "tests/started.test.ts",
            "tests/swatches.test.ts",
            "tests/via-apply.test.ts",
            "tests/via-call.test.ts"
        ])
    );
}

#[test]
fn tests_plan_json_distinguishes_vitest_data_and_initialization() {
    let display = json!([
        "tests/display.test.ts",
        "tests/panel.test.ts",
        "tests/theme.test.ts"
    ]);
    for (changed, config, expected) in [
        ("src/standby.txt", ".no-mistakes.yml", json!([])),
        ("src/unused-panel.txt", ".no-mistakes.yml", json!([])),
        ("src/unused-panel-method.txt", ".no-mistakes.yml", json!([])),
        (
            "src/panel.txt",
            ".no-mistakes.yml",
            json!(["tests/panel.test.ts"]),
        ),
        (
            "src/panel-helper.txt",
            ".no-mistakes.yml",
            json!(["tests/panel.test.ts"]),
        ),
        (
            "src/dynamic-panel.txt",
            ".no-mistakes.yml",
            json!(["tests/panel.test.ts"]),
        ),
        (
            "src/dynamic-sibling.txt",
            ".no-mistakes.yml",
            json!(["tests/panel.test.ts"]),
        ),
        ("src/installed.txt", ".no-mistakes.yml", display.clone()),
        (
            "src/palette.json",
            ".no-mistakes.yml",
            json!(["tests/theme.test.ts"]),
        ),
        (
            "src/theme.json",
            ".no-mistakes.yml",
            json!(["tests/theme.test.ts"]),
        ),
        ("src/theme.json", ".transformed.yml", display),
    ] {
        let root = fixture_root("vitest-barrel-initialization");
        let output = tests_plan_json_impl(crate::options::test_json_arg(
            json!({
                "root": root,
                "config": std::path::Path::new(&root).join(config),
                "framework": "vitest",
                "environment": "pullRequest",
                "changedFiles": [changed]
            })
            .to_string(),
        ))
        .unwrap();
        let plan: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert_eq!(plan["fallback_triggered"], false);
        assert_eq!(
            plan["groups"][0]["selected"], expected,
            "{changed} with {config}"
        );
    }
}

#[test]
fn tests_plan_json_selects_dual_workspace_entries_by_load_kind() {
    assert_eq!(
        selected_for_changed_files(&["packages/lamp/boot.cjs"]),
        vec![
            "tests/both-dual-label.test.ts".to_owned(),
            "tests/require-dual-label.test.ts".to_owned(),
        ]
    );
    assert_eq!(
        selected_for_changed_files(&["packages/lamp/boot.mjs"]),
        vec![
            "tests/both-dual-label.test.ts".to_owned(),
            "tests/import-dual-label.test.ts".to_owned(),
        ]
    );
}
