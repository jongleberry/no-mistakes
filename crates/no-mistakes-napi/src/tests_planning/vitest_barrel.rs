#[test]
fn tests_plan_json_preserves_vitest_runtime_paths_through_barrels() {
    let plan = tests_plan_json_impl(crate::options::test_json_arg(
        json!({
            "root": fixture_root("vitest-barrel-initialization"),
            "framework": "vitest",
            "environment": "pullRequest",
            "changedFiles": [
                "packages/lamp/boot.ts",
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
            "tests/chained.test.ts",
            "tests/immediate.test.ts",
            "tests/inline.test.ts",
            "tests/invoked.test.ts",
            "tests/lazy.test.ts",
            "tests/load.test.ts",
            "tests/local-await.test.ts",
            "tests/local-loaders.test.ts",
            "tests/local-require.test.ts",
            "tests/meter.test.ts",
            "tests/registered.test.ts",
            "tests/resource.test.ts",
            "tests/standby.test.ts",
            "tests/started.test.ts",
            "tests/swatches.test.ts",
            "tests/via-apply.test.ts",
            "tests/via-call.test.ts"
        ])
    );
}
