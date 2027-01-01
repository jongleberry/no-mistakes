// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{fixture, run, stdout};
use serde_json::{json, Value};

fn plan(changed: &str) -> Value {
    plan_fixture("vitest-barrel-by-export", changed)
}

fn plan_fixture(name: &str, changed: &str) -> Value {
    plan_input(name, "--changed-file", changed)
}

fn plan_input(name: &str, option: &str, input: &str) -> Value {
    let root = fixture(name);
    let output = run(&[
        "tests",
        "plan", "vitest",
        "--full-suite-threshold=off",
        "--root",
        root.to_str().unwrap(),
        "--environment",
        "pullRequest",
        option,
        input,
        "--format",
        "json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(plan["fallback_triggered"], false);
    plan
}

#[test]
fn vitest_ignores_unused_reexports() {
    // The Vite alias and tsconfig paths point to the same barrel.
    let unused = plan("palette/unused.ts");
    assert_eq!(unused["selected_tests"], json!([]));
    assert!(unused.get("execution_targets").is_none());
}

#[test]
fn vitest_traces_star_and_renamed_reexports() {
    let star = plan("palette/warm.ts");
    assert_eq!(
        star["groups"][0]["selected"],
        json!(["tests/badge.test.ts"])
    );
    assert_eq!(
        star["selected_tests"][0]["reasons"][0]["path"],
        json!([
            "palette/warm.ts",
            "palette/index.ts#amber",
            "src/badge.ts",
            "tests/badge.test.ts"
        ])
    );
    let renamed = plan("palette/cool.ts");
    assert_eq!(
        renamed["groups"][0]["selected"],
        json!(["tests/banner.test.ts"])
    );
    assert_eq!(
        renamed["selected_tests"][0]["reasons"][0]["path"],
        json!([
            "palette/cool.ts",
            "palette/index.ts#shade",
            "src/banner.ts",
            "tests/banner.test.ts"
        ])
    );
}

#[test]
fn vitest_keeps_file_level_dependencies_when_needed() {
    assert_eq!(
        plan("ambient/dark.ts")["groups"][0]["selected"],
        json!([
            "tests/import-actual.test.ts",
            "tests/import-mock.test.ts",
            "tests/namespace.test.ts"
        ])
    );
    assert_eq!(
        plan("palette/index.ts")["groups"][0]["selected"],
        json!(["tests/badge.test.ts", "tests/banner.test.ts"])
    );
}

#[test]
fn vitest_traces_initialization_through_star_reexports() {
    let plan = plan("ambient/install.ts");
    assert_eq!(
        plan["groups"][0]["selected"],
        json!(["tests/registered.test.ts"])
    );
    assert_eq!(
        plan["selected_tests"][0]["reasons"][0]["path"],
        json!([
            "ambient/install.ts",
            "ambient/installed.ts",
            "ambient/registered.ts",
            "tests/registered.test.ts"
        ])
    );
}

#[test]
fn vitest_barrel_initialization_keeps_runtime_and_type_paths_distinct() {
    let fixture = "vitest-barrel-initialization";
    let display = &[
        "tests/display.test.ts",
        "tests/panel.test.ts",
        "tests/theme.test.ts",
    ][..];
    let cases: &[(&str, &[&str])] = &[
        ("src/standby.txt", &[]),
        ("src/unused-panel.txt", &[]),
        ("src/unused-panel-method.txt", &[]),
        ("src/uncalled-closure.txt", &[]),
        ("src/returned-closure.txt", &["tests/panel.test.ts"]),
        ("src/base.txt", &["tests/panel.test.ts"]),
        ("src/named.json", display),
        ("src/palette.json", &["tests/theme.test.ts"]),
        ("src/panel.txt", &["tests/panel.test.ts"]),
        ("src/panel-helper.txt", &["tests/panel.test.ts"]),
        ("src/dynamic-panel.txt", &["tests/panel.test.ts"]),
        ("src/dynamic-sibling.txt", &["tests/panel.test.ts"]),
        ("src/installed.txt", display),
        ("src/key.txt", display),
        ("src/decorator.txt", display),
        ("src/static.txt", display),
        ("src/theme.json", &["tests/theme.test.ts"]),
        // TypeScript resolves the shim while Vitest loads the package entry.
        (
            "packages/lamp/boot.ts",
            &[
                "tests/active.test.ts",
                "tests/chained.test.ts",
                "tests/inline.test.ts",
                "tests/load.test.ts",
                "tests/standby.test.ts",
                "tests/started.test.ts",
            ],
        ),
        (
            "packages/lamp/install.ts",
            &["tests/lazy.test.ts", "tests/registered.test.ts"],
        ),
        (
            "packages/lamp/boot.cjs",
            &[
                "tests/both-dual-label.test.ts",
                "tests/require-dual-label.test.ts",
            ],
        ),
        (
            "packages/lamp/boot.mjs",
            &[
                "tests/both-dual-label.test.ts",
                "tests/import-dual-label.test.ts",
            ],
        ),
        (
            "packages/lamp/boot-require-values.ts",
            &["tests/require-barrel-label.test.ts"],
        ),
        (
            "packages/lamp/setting.ts",
            &["tests/lazy.test.ts", "tests/registered.test.ts"],
        ),
        (
            "src/config.json",
            &["tests/asset.test.ts", "tests/local-loaders.test.ts"],
        ),
        (
            "src/local-boot.ts",
            &[
                "tests/immediate.test.ts",
                "tests/local-await.test.ts",
                "tests/local-loaders.test.ts",
                "tests/via-call.test.ts",
            ],
        ),
        (
            "src/local-required.cjs",
            &[
                "tests/invoked.test.ts",
                "tests/local-loaders.test.ts",
                "tests/local-require.test.ts",
                "tests/via-apply.test.ts",
            ],
        ),
        (
            "src/setting.txt",
            &["tests/local-loaders.test.ts", "tests/resource.test.ts"],
        ),
        ("src/range.json", &["tests/meter.test.ts"]),
        ("src/scale.json", &["tests/meter.test.ts"]),
        ("src/swatches.ts", &["tests/swatches.test.ts"]),
        ("src/shape.ts", &["tests/shape.test.ts"]),
        (
            "src/computed.ts",
            &["tests/curated-label.test.ts", "tests/swatches.test.ts"],
        ),
    ];
    let mut reports = serde_json::Map::new();
    for (changed, expected) in cases {
        let plan = plan_fixture(fixture, changed);
        assert_eq!(
            plan["groups"][0]["selected"],
            json!(expected),
            "{changed}: {plan:#}"
        );
        reports.insert((*changed).to_owned(), plan["selected_tests"].clone());
    }
    insta::assert_snapshot!(
        "vitest_barrel_initialization_selected_tests",
        serde_json::to_string_pretty(&reports).unwrap()
    );
}

#[test]
fn vitest_reaches_instance_initializers_through_factories() {
    let fixture = "vitest-barrel-initialization";
    let factory = plan_fixture(fixture, "src/brightness.cjs");
    assert_eq!(
        factory["groups"][0]["selected"],
        json!(["tests/build.test.ts"])
    );
}

#[test]
fn vitest_keeps_removed_initializers_and_narrows_literal_edits() {
    let name = "vitest-barrel-initialization";
    let plan = |file: &str| plan_input(name, "--diff", fixture(name).join(file).to_str().unwrap());
    assert_eq!(
        plan("tones.diff")["groups"][0]["selected"],
        json!(["tests/tones.test.ts"])
    );
    assert_eq!(
        plan("elide.diff")["groups"][0]["selected"],
        json!(["tests/evening.test.ts"])
    );
    assert_eq!(
        plan("order.diff")["groups"][0]["selected"],
        json!(["tests/order.test.ts"])
    );
    assert_eq!(
        plan("empty-export.diff")["groups"][0]["selected"],
        json!(["tests/silent.test.ts"])
    );
    for ext in ["mjs", "ts"] {
        assert_eq!(
            plan(&format!("format-{ext}.diff"))["groups"][0]["selected"],
            json!([format!("tests/format-{ext}.test.ts")]),
        );
    }
    for patch in ["remove-effect.diff", "remove-reexport.diff"] {
        assert_eq!(
            plan(patch)["groups"][0]["selected"],
            json!(["tests/curated-label.test.ts", "tests/swatches.test.ts"]),
            "{patch}"
        );
    }
    assert_eq!(
        plan("literal-edit.diff")["groups"][0]["selected"],
        json!(["tests/swatches.test.ts"])
    );
}

#[test]
fn vitest_keeps_json_initialization_with_a_transform() {
    let root = fixture("vitest-barrel-initialization");
    let output = run(&[
        "tests",
        "plan",
        "vitest",
        "--root",
        root.to_str().unwrap(),
        "--config",
        ".transformed.yml",
        "--environment",
        "pullRequest",
        "--changed-file",
        "src/theme.json",
        "--format",
        "json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(plan["fallback_triggered"], false);
    assert_eq!(
        plan["groups"][0]["selected"],
        json!([
            "tests/display.test.ts",
            "tests/panel.test.ts",
            "tests/theme.test.ts"
        ])
    );
}

#[test]
fn vitest_lazy_barrel_keeps_uncertain_reads_and_load_effects() {
    let selected = |changed: &str| {
        plan_fixture("vitest-lazy-palette", changed)["groups"][0]["selected"].clone()
    };
    assert_eq!(
        selected("cool.ts"),
        json!([
            "actual.test.ts",
            "computed.test.ts",
            "conditional.test.ts",
            "glob.test.ts",
            "mint.test.ts",
            "missing.test.ts",
            "mixed.test.ts",
            "optional.test.ts",
            "reassigned.test.ts",
            "thenable.test.ts"
        ])
    );
    assert_eq!(
        selected("warm.ts"),
        json!([
            "actual.test.ts",
            "blush.test.ts",
            "computed.test.ts",
            "conditional.test.ts",
            "glob.test.ts",
            "missing.test.ts",
            "mixed.test.ts",
            "optional.test.ts",
            "reassigned.test.ts",
            "shadow.test.ts",
            "thenable.test.ts"
        ])
    );
    assert_eq!(selected("register.ts"), selected("paints.ts"));
    assert_eq!(selected("register.ts").as_array().unwrap().len(), 12);
    assert_eq!(selected("finish.ts"), json!(["thenable.test.ts"]));
    let missing = plan_fixture("vitest-lazy-palette", "absent.ts");
    assert_eq!(missing["warnings"][0]["type"], "unknown-changed-file");
}

#[test]
fn lazy_barrel_mock() {
    let plan = plan_fixture("vitest-lazy-mock", "cool.ts");
    assert_eq!(plan["groups"][0]["selected"], json!(["shade.test.ts"]));
}

#[test]
fn lazy_barrel_do_mock() {
    let plan = plan_fixture("vitest-lazy-do-mock", "cool.ts");
    assert_eq!(plan["groups"][0]["selected"], json!(["shade.test.ts"]));
}

#[test]
fn lazy_barrel_named() {
    let plan = plan_fixture("vitest-lazy-named", "cool.ts");
    assert_eq!(plan["groups"][0]["selected"], json!(["shade.test.ts"]));
}

#[test]
fn lazy_barrel_setup() {
    let plan = plan_fixture("vitest-lazy-setup", "cool.ts");
    assert_eq!(plan["groups"][0]["selected"], json!(["shade.test.ts"]));
}

#[test]
fn lazy_barrel_shared() {
    let plan = plan_fixture("vitest-lazy-shared", "cool.ts");
    assert_eq!(plan["groups"][0]["selected"], json!(["shade.test.ts"]));
}

#[test]
fn lazy_barrel_actual_helper() {
    let plan = plan_fixture("vitest-lazy-actual-helper", "cool.ts");
    assert_eq!(plan["groups"][0]["selected"], json!(["shade.test.ts"]));
}

#[test]
fn lazy_barrel_mock_helper() {
    let plan = plan_fixture("vitest-lazy-mock-helper", "cool.ts");
    assert_eq!(plan["groups"][0]["selected"], json!(["shade.test.ts"]));
}
