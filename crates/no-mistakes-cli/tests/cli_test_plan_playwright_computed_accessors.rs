// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{run, stdout};
use std::path::PathBuf;

fn fixture_root() -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/check-runner/playwright-computed-accessors/fixture"),
    )
}

fn run_plan(args: &[&str]) -> serde_json::Value {
    let output = run(args);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "command failed ({args:?}):\nstderr: {stderr}\nstdout: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    serde_json::from_str(&stdout(&output))
        .unwrap_or_else(|err| panic!("invalid JSON ({err}): {}", stdout(&output)))
}

#[test]
fn playwright_preserves_runner_labels_for_uncertain_dependency_names() {
    let root = crate::common::fixture("plover-names");
    let query = |args: &[&str]| {
        let mut command = args.to_vec();
        command.extend(["--root", root.to_str().unwrap(), "--format", "json"]);
        run_plan(&command)
    };
    for (trigger, label) in [
        ("sow.txt", "seed"),
        ("fly.txt", "wren"),
        ("land.txt", "finch"),
    ] {
        for input in [trigger.to_string(), format!("{label}.json")] {
            let plan = query(&["tests", "plan", "playwright", "--full-suite-threshold=off", "--changed-file", &input]);
            let selected = plan["selected_tests"].as_array().unwrap();
            let test = selected
                .iter()
                .find(|test| test["test_file"] == format!("{label}/wing.spec.ts"))
                .unwrap_or_else(|| panic!("{input}: {plan}"));
            let target = &test["targets"][0];
            assert_eq!(target["project"], label, "{plan}");
            assert!(
                target["runner_args"]
                    .as_array()
                    .unwrap()
                    .windows(2)
                    .any(|args| args[0] == "--project" && args[1] == label),
                "{plan}"
            );
            if input == trigger {
                assert_eq!(selected.len(), 1, "{plan}");
            }
        }
    }
    for (label, consumer, confirmed) in [("seed", "viewer", false), ("wren", "twin", true)] {
        let input = format!("{label}/wing.spec.ts");
        let downstream = format!("{consumer}/wing.spec.ts");
        let report = query(&["dependents", &input]);
        assert_eq!(
            report["files"]
                .as_array()
                .unwrap()
                .iter()
                .any(|row| row["path"] == downstream),
            confirmed,
            "{report}"
        );
        let plan = query(&["tests", "plan", "playwright", "--full-suite-threshold=off", "--changed-file", &input]);
        let reader = plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .find(|test| test["test_file"] == downstream)
            .unwrap_or_else(|| panic!("{plan}"));
        assert_eq!(
            reader["confidence"],
            if confirmed { "high" } else { "low" },
            "{plan}"
        );
    }
}

#[test]
fn computed_directory_accessors_preserve_uncertainty_in_test_plans() {
    let root = fixture_root();
    let root_str = root.to_str().unwrap();

    for config in [
        ".project-computed.yml",
        ".root-computed-inherited.yml",
        ".root-computed-empty.yml",
    ] {
        let plan = run_plan(&[
            "tests",
            "plan", "playwright",
            "--full-suite-threshold=off",
            "--root",
            root_str,
            "--config",
            config,
            "--changed-file",
            "root/leak.spec.ts",
            "--format",
            "json",
        ]);
        assert_eq!(plan["fallback_triggered"], true, "{config}: {plan}");
        assert!(
            plan["selected_tests"].as_array().unwrap().is_empty(),
            "{config}: {plan}"
        );

        let strict = run(&[
            "tests",
            "plan", "playwright",
            "--full-suite-threshold=off",
            "--root",
            root_str,
            "--config",
            config,
            "--changed-file",
            "root/leak.spec.ts",
            "--unresolved-config",
            "error",
            "--json",
        ]);
        assert_eq!(strict.status.code(), Some(2), "{config}");
        assert!(strict.stdout.is_empty(), "{config}");
        assert!(
            String::from_utf8_lossy(&strict.stderr)
                .contains("Cannot determine all Playwright projects"),
            "{config}: {}",
            String::from_utf8_lossy(&strict.stderr)
        );
    }

    for config in [".project-computed.yml", ".root-computed-inherited.yml"] {
        let sibling = run_plan(&[
            "tests",
            "plan", "playwright",
            "--full-suite-threshold=off",
            "--root",
            root_str,
            "--config",
            config,
            "--changed-file",
            "sibling/ok.spec.ts",
            "--format",
            "json",
        ]);
        let tests = sibling["selected_tests"].as_array().unwrap();
        let direct = tests
            .iter()
            .find(|test| test["test_file"] == "sibling/ok.spec.ts")
            .unwrap_or_else(|| panic!("{config}: {sibling}"));
        assert_eq!(direct["confidence"], "high");
        assert_eq!(direct["targets"][0]["project"], "sibling");
        // Only a project-level computed key can also hide dependencies.
        for test in tests.iter().filter(|test| *test != direct) {
            assert_eq!(config, ".project-computed.yml");
            assert_eq!(test["confidence"], "low");
            assert_eq!(test["targets"][0]["project"], "computed");
            assert_eq!(
                test["reasons"][0]["via"][0],
                "possible-playwright-project-dependency"
            );
        }
    }

    for config in [".project-computed-settled.yml", ".root-computed-settled.yml"] {
        let plan = run_plan(&[
            "tests",
            "plan", "playwright",
            "--full-suite-threshold=off",
            "--root",
            root_str,
            "--config",
            config,
            "--changed-file",
            "settled/ok.spec.ts",
            "--unresolved-config",
            "error",
            "--json",
        ]);
        assert_eq!(plan["fallback_triggered"], false, "{config}: {plan}");
        assert_eq!(
            plan["warnings"],
            serde_json::json!([]),
            "{config}: {plan}"
        );
        assert_eq!(
            plan["selected_tests"][0]["test_file"], "settled/ok.spec.ts",
            "{config}: {plan}"
        );
    }

    for config in [".root-computed-empty.yml", ".project-computed-only.yml"] {
        let unrelated = run_plan(&[
            "tests",
            "plan", "playwright",
            "--full-suite-threshold=off",
            "--root",
            root_str,
            "--config",
            config,
            "--changed-file",
            "tests/e2e/unrelated.spec.ts",
            "--format",
            "json",
        ]);
        assert_eq!(unrelated["fallback_triggered"], true, "{config}: {unrelated}");
        assert!(
            unrelated["selected_tests"].as_array().unwrap().is_empty(),
            "{config}: {unrelated}"
        );
    }

    let explicit = run_plan(&[
        "tests",
        "plan", "playwright",
        "--full-suite-threshold=off",
        "--root",
        root_str,
        "--config",
        ".explicit-policy-multi-config.yml",
        "--changed-file",
        "settled/ok.spec.ts",
        "--format",
        "json",
    ]);
    let selected = explicit["selected_tests"].as_array().unwrap();
    assert_eq!(selected.len(), 1, "{explicit}");
    assert_eq!(selected[0]["test_file"], "settled/ok.spec.ts", "{explicit}");
    assert_eq!(
        explicit["execution_targets"][0]["config"], "project-computed-only.config.ts",
        "{explicit}"
    );
    assert_eq!(
        explicit["execution_targets"][0]["project"], "desktop",
        "{explicit}"
    );
    let runner_args = explicit["execution_targets"][0]["runner_args"]
        .as_array()
        .unwrap();
    assert!(
        runner_args
            .windows(2)
            .any(|pair| pair == ["--config", "project-computed-only.config.ts"]),
        "{explicit}"
    );

    for changed in ["root/leak.spec.ts", "tests/e2e/unrelated.spec.ts"] {
        let unmatched = run_plan(&[
            "tests",
            "plan", "playwright",
            "--full-suite-threshold=off",
            "--root",
            root_str,
            "--config",
            ".explicit-policy-multi-config.yml",
            "--changed-file",
            changed,
            "--format",
            "json",
        ]);
        assert!(
            unmatched["selected_tests"].as_array().unwrap().is_empty(),
            "{changed}: {unmatched}"
        );
    }
}
