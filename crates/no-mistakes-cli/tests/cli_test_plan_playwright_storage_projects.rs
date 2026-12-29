// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{fixture, run, stdout};
use serde_json::{json, Value};

#[test]
fn changed_playwright_setup_direct_seed_reaches_an_importer_in_another_config() {
    let root = fixture("murre-bridge");
    let seed = "sand/seed/wing.spec.ts";
    for (mut args, config) in [
        (
            vec!["tests", "plan", "playwright", "--full-suite-threshold=off", "--changed-file"],
            ".no-mistakes.yml",
        ),
        (
            vec!["tests", "plan", "playwright", "--full-suite-threshold=off", "--changed-file"],
            "import-only.yml",
        ),
        (vec!["tests", "plan", "--full-suite-threshold=off", "--changed-file"], "import-only.yml"),
        (vec!["tests", "plan", "--full-suite-threshold=off", "--entrypoint"], "import-only.yml"),
        (vec!["tests", "impact"], "import-only.yml"),
    ] {
        let configured = args.contains(&"playwright");
        args.extend([
            seed,
            "--config",
            config,
            "--root",
            root.to_str().unwrap(),
            "--format",
            "json",
        ]);
        let output = run(&args);
        assert!(output.status.success(), "{output:?}");
        let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
        let selected = plan["selected_tests"].as_array().unwrap();
        let files = selected
            .iter()
            .map(|test| test["test_file"].as_str().unwrap())
            .collect::<Vec<_>>();
        // Shore and foam have the same dependency shape but no import from seed.
        let mut expected = vec![seed, "tide/bridge/wing.spec.ts", "tide/leaf/wing.spec.ts"];
        if config == ".no-mistakes.yml" {
            expected.insert(0, "sand/beak/wing.spec.ts");
        }
        assert_eq!(files, expected, "{plan}");
        if !configured {
            let bridge = &selected[1];
            assert_eq!(bridge["confidence"], "high");
            assert_eq!(bridge["reasons"][0]["via"], json!(["dependency"]));
            assert_eq!(plan["warnings"], json!([]));
        }
        let leaf = selected.last().unwrap();
        assert_eq!(leaf["confidence"], "high");
        if configured {
            assert_eq!(leaf["targets"][0]["project"], "leaf");
        }
        assert_eq!(
            leaf["reasons"][0]["path"],
            json!([seed, "tide/bridge/wing.spec.ts", "tide/leaf/wing.spec.ts"])
        );
        assert_eq!(
            leaf["reasons"][0]["via"],
            json!(["dependency", "playwright-project-dependency"])
        );
    }
}

#[test]
fn changed_playwright_setup_generic_deletion_keeps_fallback_importer_as_seed() {
    let copy = crate::saved_fixture::materialize_path(&fixture("osprey-projects"));
    let root = copy.path();
    std::fs::remove_file(root.join("removed.ts")).unwrap();
    let output = run(&[
        "tests",
        "plan",
        "--diff",
        root.join("removed.diff").to_str().unwrap(),
        "--config",
        "recover.yml",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let selected = plan["selected_tests"].as_array().unwrap();
    assert_eq!(selected.len(), 1, "{plan}");
    assert_eq!(selected[0]["test_file"], "coast/bay.spec.ts");
    assert_eq!(selected[0]["confidence"], "low");
    assert_eq!(selected[0]["reasons"][0]["changed_file"], "removed.ts");
    assert!(selected[0].get("targets").is_none());
}

#[test]
fn changed_playwright_setup_generic_deletion_follows_the_former_project() {
    let copy = crate::saved_fixture::materialize_path(&fixture("osprey-projects"));
    let root = copy.path();
    std::fs::remove_file(root.join("start/seed.spec.ts")).unwrap();
    for config in ["empty.yml", "fallback.yml"] {
        let output = run(&[
            "tests",
            "plan",
            "--diff",
            root.join("delete-seed.diff").to_str().unwrap(),
            "--root",
            root.to_str().unwrap(),
            "--config",
            config,
            "--format",
            "json",
        ]);
        assert!(output.status.success(), "{output:?}");
        let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
        let selected = plan["selected_tests"].as_array().unwrap();
        assert_eq!(selected.len(), 1, "{config} {plan}");
        assert_eq!(selected[0]["test_file"], "coast/bay.spec.ts");
        assert_eq!(
            selected[0]["reasons"][0]["changed_file"],
            "start/seed.spec.ts"
        );
    }
}

#[test]
fn changed_playwright_setup_wrapped_arrays_preserve_proven_edges() {
    let root = fixture("grebe-projects");
    for changed in ["start/seed.spec.ts", "title.ts"] {
        for mut args in [
            vec!["tests", "plan", "--full-suite-threshold=off", "--changed-file"],
            vec!["tests", "plan", "--full-suite-threshold=off", "--entrypoint"],
            vec!["tests", "impact"],
        ] {
            args.extend([
                changed,
                "--root",
                root.to_str().unwrap(),
                "--config",
                "wrapped.yml",
                "--format",
                "json",
            ]);
            let output = run(&args);
            assert!(output.status.success(), "{output:?}");
            let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
            let selected = plan["selected_tests"].as_array().unwrap();
            assert_eq!(selected.len(), 3, "{plan}");
            assert_eq!(selected[0]["test_file"], "coast/bay.spec.ts");
            assert_eq!(selected[1]["test_file"], "delta/leaf.spec.ts");
            for test in &selected[..2] {
                assert_eq!(test["confidence"], "high");
                assert_eq!(
                    test["reasons"][0]["via"]
                        .as_array()
                        .unwrap()
                        .last()
                        .unwrap(),
                    "playwright-project-dependency"
                );
            }
        }
    }
}

#[test]
fn changed_playwright_setup_inferred_consumer_reseeds_shared_owners() {
    check_relay("grebe-projects", "relay.yml", "coast/bay.spec.ts");
    check_relay("siskin-channel", "imported.yml", "channel/bridge.spec.ts");
}

fn check_relay(case: &str, config: &str, bridge: &str) {
    let root = fixture(case);
    for mut args in [
        vec!["tests", "plan", "playwright", "--full-suite-threshold=off", "--changed-file"],
        vec!["tests", "plan", "--full-suite-threshold=off", "--changed-file"],
        vec!["tests", "plan", "--full-suite-threshold=off", "--entrypoint"],
        vec!["tests", "impact"],
    ] {
        args.extend([
            "state.json",
            "--root",
            root.to_str().unwrap(),
            "--config",
            config,
            "--format",
            "json",
        ]);
        let output = run(&args);
        assert!(output.status.success(), "{output:?}");
        let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
        let selected = plan["selected_tests"].as_array().unwrap();
        assert_eq!(selected.len(), 3, "{plan}");
        assert_eq!(selected[0]["test_file"], bridge);
        assert_eq!(selected[1]["test_file"], "delta/leaf.spec.ts");
        assert_eq!(selected[1]["confidence"], "low");
        assert_eq!(selected[2]["test_file"], "start/seed.spec.ts");
    }
}

#[test]
fn changed_playwright_setup_shared_reader_and_uncertain_middle() {
    let root = fixture("grebe-projects");
    for (config, changed) in [
        ("shared.yml", "state.json"),
        ("middle.yml", "start/seed.spec.ts"),
        ("middle.yml", "title.ts"),
        ("partial.yml", "start/seed.spec.ts"),
        ("partial.yml", "title.ts"),
    ] {
        let mut commands = vec![
            vec!["tests", "plan", "--full-suite-threshold=off", "--changed-file", changed],
            vec!["tests", "plan", "--full-suite-threshold=off", "--entrypoint", changed],
            vec!["tests", "impact", changed],
        ];
        if config == "shared.yml" {
            commands.push(vec![
                "tests",
                "plan", "playwright",
                "--full-suite-threshold=off",
                "--changed-file",
                changed,
            ]);
        }
        for mut args in commands {
            args.extend([
                "--root",
                root.to_str().unwrap(),
                "--config",
                config,
                "--format",
                "json",
            ]);
            let output = run(&args);
            assert!(output.status.success(), "{output:?}");
            let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
            let selected = plan["selected_tests"].as_array().unwrap();
            assert_eq!(selected.len(), 2, "{args:?} {plan}");
            let leaf = &selected[0];
            assert_eq!(leaf["test_file"], "delta/leaf.spec.ts");
            assert_eq!(selected[1]["test_file"], "start/seed.spec.ts");
            if config == "shared.yml" {
                assert_eq!(leaf["confidence"], "low");
            } else {
                assert_eq!(leaf["confidence"], "high");
                assert_eq!(
                    leaf["reasons"][0]["via"]
                        .as_array()
                        .unwrap()
                        .last()
                        .unwrap(),
                    "playwright-project-dependency"
                );
            }
        }
    }
}

#[test]
fn changed_playwright_storage_state_traces_direct_readers_across_configs() {
    let root = fixture("grebe-projects");
    for (config, confidence) in [("direct.yml", "high"), ("uncertain.yml", "low")] {
        for scoped in [false, true] {
            let mut args = vec![
                "tests",
                "plan", "playwright",
                "--full-suite-threshold=off",
                "--root",
                root.to_str().unwrap(),
                "--config",
                config,
                "--changed-file",
                "state.json",
                "--format",
                "json",
            ];
            if scoped {
                args.extend(["--include-glob", "delta/**"]);
            }
            let output = run(&args);
            assert!(output.status.success(), "{output:?}");
            let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
            let selected = plan["selected_tests"].as_array().unwrap();
            assert!(!selected
                .iter()
                .any(|test| test["test_file"] == "shore/island.spec.ts"));
            if scoped {
                assert_eq!(selected.len(), 1, "{plan}");
            }
            let leaf = selected
                .iter()
                .find(|test| test["test_file"] == "delta/leaf.spec.ts")
                .unwrap_or_else(|| panic!("{plan}"));
            assert_eq!(leaf["confidence"], confidence, "{plan}");
            assert_eq!(leaf["targets"][0]["project"], "leaf");
            assert_eq!(
                leaf["reasons"][0]["path"],
                json!(["state.json", "start/seed.spec.ts", "delta/leaf.spec.ts"])
            );
            assert_eq!(
                leaf["reasons"][0]["via"],
                json!(["playwright-storage-state", "playwright-project-dependency"])
            );
        }
    }
}

#[test]
fn changed_playwright_setup_configured_consumers_keep_their_owner_and_scope() {
    let root = fixture("grebe-projects");
    for (config, changed, scope, project) in [
        (
            "consumer.yml",
            "start/seed.spec.ts",
            "coast/bay.spec.ts",
            "bay",
        ),
        ("consumer.yml", "start/seed.spec.ts", "shore/**", ""),
        (
            "nested-reader.yml",
            "state.json",
            "coast/bay.spec.ts",
            "bay",
        ),
        ("nested-reader.yml", "state.json", "shore/**", ""),
        ("bridge.yml", "state.json", "delta/leaf.spec.ts", "leaf"),
    ] {
        let output = run(&[
            "tests",
            "plan", "playwright",
            "--full-suite-threshold=off",
            "--root",
            root.to_str().unwrap(),
            "--config",
            config,
            "--changed-file",
            changed,
            "--include-glob",
            scope,
            "--format",
            "json",
        ]);
        assert!(output.status.success(), "{output:?}");
        let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
        let tests = plan["selected_tests"].as_array().unwrap();
        if project.is_empty() {
            assert!(tests.is_empty(), "{plan}");
            continue;
        }
        assert_eq!(tests.len(), 1, "{plan}");
        let test = &tests[0];
        assert_eq!(test["test_file"], scope);
        let target = test["targets"]
            .as_array()
            .unwrap()
            .iter()
            .find(|target| target["project"] == project)
            .unwrap_or_else(|| panic!("{plan}"));
        assert_eq!(test["reasons"][0]["changed_file"], changed);
        if project == "leaf" {
            assert_eq!(test["confidence"], "low");
            assert_eq!(
                test["reasons"][0]["path"],
                json!(["state.json", "coast/bay.spec.ts", "delta/leaf.spec.ts"])
            );
        } else {
            assert_eq!(target["config"], "consumer.config.ts");
        }
    }
}

#[test]
fn changed_playwright_setup_parent_remains_a_configured_prerequisite() {
    let root = fixture("grebe-projects");
    let output = run(&[
        "tests",
        "plan", "playwright",
        "--full-suite-threshold=off",
        "--root",
        root.to_str().unwrap(),
        "--config",
        "parent.yml",
        "--changed-file",
        "start/seed.spec.ts",
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let tests = plan["selected_tests"].as_array().unwrap();
    assert_eq!(tests.len(), 2, "{plan}");
    assert_eq!(tests[0]["test_file"], "coast/bay.spec.ts");
    assert_eq!(tests[0]["targets"][0]["project"], "bay");
    assert_eq!(tests[0]["confidence"], "high");
    assert_eq!(tests[1]["test_file"], "start/seed.spec.ts");
}

#[test]
fn changed_playwright_setup_inferred_bridge_reaches_another_configs_leaf() {
    let root = fixture("grebe-projects");
    for mut args in [
        vec!["tests", "plan", "--full-suite-threshold=off", "--changed-file", "state.json"],
        vec!["tests", "plan", "--full-suite-threshold=off", "--entrypoint", "state.json"],
        vec!["tests", "impact", "state.json"],
    ] {
        args.extend([
            "--root",
            root.to_str().unwrap(),
            "--config",
            "bridge.yml",
            "--format",
            "json",
        ]);
        let output = run(&args);
        assert!(output.status.success(), "{output:?}");
        let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
        let selected = plan["selected_tests"].as_array().unwrap();
        assert_eq!(selected.len(), 3, "{plan}");
        let leaf = &selected[1];
        assert_eq!(leaf["test_file"], "delta/leaf.spec.ts");
        assert_eq!(leaf["confidence"], "low");
        assert_eq!(
            leaf["reasons"][0]["path"],
            json!([
                "state.json",
                "start/seed.spec.ts",
                "coast/bay.spec.ts",
                "delta/leaf.spec.ts"
            ])
        );
        assert_eq!(
            leaf["reasons"][0]["via"],
            json!([
                "playwright-storage-state",
                "possible-playwright-project-dependency",
                "playwright-project-dependency"
            ])
        );
    }
}

#[test]
fn changed_playwright_setup_overlapping_configs_keep_confirmed_edges() {
    check_consumers("parent.yml", "start/seed.spec.ts", "high");
}

#[test]
fn changed_playwright_setup_opaque_storage_reader_reaches_possible_dependents() {
    check_consumers("opaque.yml", "state.json", "low");
    check_consumers("possible.yml", "state.json", "low");
    check_reader("avocet-reads", "possible.yml", "state.json", "low");
}

fn check_consumers(config: &str, path: &str, confidence: &str) {
    check_reader("grebe-projects", config, path, confidence);
}

fn check_reader(case: &str, config: &str, path: &str, confidence: &str) {
    let root = fixture(case);
    for mut args in [
        vec!["tests", "plan", "--full-suite-threshold=off", "--changed-file", path],
        vec!["tests", "plan", "--full-suite-threshold=off", "--entrypoint", path],
        vec!["tests", "impact", path],
    ] {
        args.extend([
            "--root",
            root.to_str().unwrap(),
            "--config",
            config,
            "--format",
            "json",
        ]);
        let output = run(&args);
        assert!(output.status.success(), "{output:?}");
        let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
        let selected = plan["selected_tests"].as_array().unwrap();
        assert_eq!(selected.len(), 2, "{plan}");
        assert_eq!(selected[1]["test_file"], "start/seed.spec.ts");
        let bay = &selected[0];
        if case == "avocet-reads" {
            assert_eq!(selected[1]["reasons"][0]["via"], json!(["asset"]));
        } else if config == "possible.yml" {
            assert_eq!(selected[1]["confidence"], "high");
            assert_eq!(selected[1]["reasons"][0]["via"], json!(["resource"]));
        }
        assert_eq!(bay["test_file"], "coast/bay.spec.ts");
        assert_eq!(bay["confidence"], confidence);
        let via = if confidence == "high" {
            json!(["playwright-project-dependency"])
        } else {
            json!([
                "playwright-storage-state",
                "possible-playwright-project-dependency"
            ])
        };
        assert_eq!(bay["reasons"][0]["via"], via);
    }
}
