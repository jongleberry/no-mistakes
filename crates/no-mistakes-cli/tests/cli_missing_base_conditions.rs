// no-mistakes-disable-file test-correspondence: exercises the compiled CLI across query boundaries
use crate::common::{run, stdout};
use serde_json::{json, Value};

fn fixture_report(name: &str, args: &[&str], exit: i32) -> Value {
    let root = crate::saved_fixture::materialize("tsconfig/lumora", name);
    let mut command = args.to_vec();
    command.extend(["--root", root.path().to_str().unwrap()]);
    let output = run(&command);
    assert_eq!(
        output.status.code(),
        Some(exit),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&stdout(&output)).unwrap()
}

#[test]
fn lumora_conditions_unconfirmed_in_check_exports_and_graph_until_settled() {
    for config in [
        None,
        Some("before-missing.json"),
        Some("before-missing-bundler.json"),
    ] {
        let mut check_args = vec!["resolve-check", "prism.ts", "--json"];
        let mut exports_args = vec!["exports-of", "prism.ts", "--no-importers", "--json"];
        let mut dependents_args = vec!["dependents", "alpha.ts", "--format", "json"];
        let mut deps_args = vec!["dependencies", "prism.ts", "--format", "json"];
        if let Some(cfg) = config {
            for args in [
                &mut check_args,
                &mut exports_args,
                &mut dependents_args,
                &mut deps_args,
            ] {
                args.extend(["--tsconfig", cfg]);
            }
        }
        let check = fixture_report("conditions", &check_args, 1);
        assert_eq!(
            check["unresolved"],
            json!(["lumora-pkg/only"]),
            "{config:?}"
        );
        assert_eq!(check["imports"][1]["resolved"], "fallback.ts", "{config:?}");

        let exports = fixture_report("conditions", &exports_args, 0);
        assert!(exports["exports"][0]["resolved"].is_null(), "{config:?}");
        assert_eq!(
            exports["exports"][1]["resolved"], "fallback.ts",
            "{config:?}: {exports}"
        );

        assert_eq!(
            fixture_report("conditions", &dependents_args, 0)["files"],
            json!([]),
            "{config:?}"
        );
        let deps = fixture_report("conditions", &deps_args, 0);
        assert_eq!(deps["files"].as_array().unwrap().len(), 1, "{config:?}");
        assert_eq!(deps["files"][0]["path"], "fallback.ts", "{config:?}");
    }

    let check = fixture_report(
        "conditions",
        &[
            "resolve-check",
            "prism.ts",
            "--tsconfig",
            "settled-bundler.json",
            "--json",
        ],
        0,
    );
    assert_eq!(check["imports"][0]["resolved"], "alpha.ts");
    assert_eq!(check["imports"][1]["resolved"], "alpha.ts");

    let exports = fixture_report(
        "conditions",
        &[
            "exports-of",
            "prism.ts",
            "--no-importers",
            "--tsconfig",
            "settled-bundler.json",
            "--json",
        ],
        0,
    );
    assert_eq!(exports["exports"][0]["resolved"], "alpha.ts");
    assert_eq!(exports["exports"][1]["resolved"], "alpha.ts");

    let dependents = fixture_report(
        "conditions",
        &[
            "dependents",
            "alpha.ts",
            "--tsconfig",
            "settled-bundler.json",
            "--format",
            "json",
        ],
        0,
    );
    assert_eq!(dependents["files"][0]["path"], "prism.ts");
}

#[test]
fn lumora_conditions_plans_keep_possible_targets_until_settled() {
    for config in [
        None,
        Some("before-missing.json"),
        Some("before-missing-bundler.json"),
    ] {
        for changed in ["alpha.ts", "fallback.ts"] {
            let mut args = vec![
                "tests",
                "plan", "vitest",
                "--full-suite-threshold=off",
                "--changed-file",
                changed,
                "--format",
                "json",
            ];
            if let Some(cfg) = config {
                args.extend(["--tsconfig", cfg]);
            }
            let plan = fixture_report("conditions", &args, 0);
            assert_eq!(plan["fallback_triggered"], false, "{config:?} {changed}");
            assert_eq!(
                plan["selected_tests"][0]["test_file"], "prism.test.ts",
                "{config:?} {changed}"
            );
        }
    }

    for config in [None, Some("before-missing.json")] {
        let mut args = vec![
            "tests",
            "impact",
            "--symbols",
            "alpha.ts#tag",
            "--format",
            "json",
        ];
        if let Some(cfg) = config {
            args.extend(["--tsconfig", cfg]);
        }
        let impact = fixture_report("conditions", &args, 0);
        assert_eq!(
            impact["selected_tests"][0]["test_file"], "prism.test.ts",
            "{config:?}"
        );
    }

    for settled in [
        "settled-node10.json",
        "before-missing-node10.json",
        "before-missing-cleared.json",
    ] {
        let plan = fixture_report(
            "conditions",
            &[
                "tests",
                "plan", "vitest",
                "--full-suite-threshold=off",
                "--changed-file",
                "alpha.ts",
                "--tsconfig",
                settled,
                "--format",
                "json",
            ],
            0,
        );
        assert_eq!(plan["selected_tests"], json!([]), "{settled}");
    }
}

#[test]
fn lumora_deleted_conditioned_target_reaches_importing_test() {
    let diff = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/tsconfig/lumora/conditions-deleted/removed.diff"
    );
    let plan = fixture_report(
        "conditions-deleted",
        &[
            "tests", "plan", "vitest", "--full-suite-threshold=off", "--diff", diff, "--format", "json",
        ],
        0,
    );
    assert_eq!(plan["selected_tests"][0]["test_file"], "prism.test.ts");
}

#[test]
fn lumora_computed_paths_keep_unconfirmed_conditions_only_in_plans() {
    let query = fixture_report(
        "computed",
        &["dependents", "alpha.ts", "--format", "json"],
        0,
    );
    assert_eq!(query["files"], json!([]));
    let all = ["branch.test.ts", "template.test.ts", "url.test.ts"];
    for (config, changed, expected) in [
        (None, "alpha.ts", &all[..]),
        (Some("before-missing.json"), "alpha.ts", &all[..]),
        (Some("settled-bundler.json"), "alpha.ts", &all[..]),
        (Some("settled-node10.json"), "alpha.ts", &[]),
        (Some("before-missing-cleared.json"), "alpha.ts", &[]),
        (None, "fallback.ts", &all[..2]),
    ] {
        let mut args = vec![
            "tests",
            "plan", "vitest",
            "--full-suite-threshold=off",
            "--changed-file",
            changed,
            "--format",
            "json",
        ];
        if let Some(config) = config {
            args.extend(["--tsconfig", config]);
        }
        let plan = fixture_report("computed", &args, 0);
        assert_eq!(plan["fallback_triggered"], false);
        let selected: Vec<_> = plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|test| test["test_file"].as_str().unwrap())
            .collect();
        assert_eq!(selected, expected, "{config:?} {changed}");
    }
}

#[test]
fn lumora_conditioned_template_matches_emitted_sources_only_in_plans() {
    let dependencies = fixture_report(
        "emitted",
        &[
            "dependencies",
            "reader.test.ts",
            "--tsconfig",
            "tsconfig.json",
            "--format",
            "json",
        ],
        0,
    );
    assert_eq!(dependencies["files"], json!([]));
    for (fixture, changed, config, selected) in [
        ("emitted", "src/feature.ts", "tsconfig.json", true),
        ("emitted", "src/feature.ts", "cleared.json", false),
        ("emitted-types", "src/view.tsx", "tsconfig.json", true),
        ("emitted-types", "src/module.mts", "tsconfig.json", true),
        ("emitted-types", "src/common.cts", "tsconfig.json", true),
        ("emitted-types", "src/component.tsx", "tsconfig.json", true),
        ("emitted-types", "src/literal.js", "tsconfig.json", true),
        ("emitted-types", "src/unrelated.js", "tsconfig.json", false),
        ("emitted-types", "src/prefix.ts", "tsconfig.json", false),
        ("emitted-types", "src/inactive.ts", "tsconfig.json", false),
    ] {
        let plan = fixture_report(
            fixture,
            &[
                "tests",
                "plan", "vitest",
                "--full-suite-threshold=off",
                "--changed-file",
                changed,
                "--tsconfig",
                config,
                "--format",
                "json",
            ],
            0,
        );
        assert_eq!(plan["fallback_triggered"], false, "{changed}");
        if selected {
            assert!(plan.get("unaccounted_changed_files").is_none(), "{changed}");
            assert_eq!(
                plan["selected_tests"][0]["test_file"], "reader.test.ts",
                "{changed}"
            );
        } else {
            assert_eq!(plan["selected_tests"], json!([]), "{changed}");
        }
        let query = fixture_report(
            fixture,
            &[
                "dependents",
                changed,
                "--tsconfig",
                config,
                "--format",
                "json",
            ],
            0,
        );
        assert_eq!(query["files"], json!([]), "{changed}");
    }
}
