#[test]
fn route_and_test_relationships_skip_specs_without_goto_path() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/playwright-page-objects-no-goto");
    for relationship in ["route", "test"] {
        let output = run(&[
            "dependents",
            "--root",
            root.to_str().unwrap(),
            "--relationship",
            relationship,
            "--verbose-timings",
            "--format",
            "json",
            "app/settings/page.tsx",
        ]);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{relationship}: {stderr}");
        let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
        let files: Vec<_> = report["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["path"].as_str().unwrap())
            .collect();
        assert!(
            files.contains(&"e2e/settings.spec.ts"),
            "{relationship}: {files:?}"
        );
        assert!(
            !files.contains(&"e2e/no-goto.spec.ts"),
            "{relationship}: {files:?}"
        );
        assert!(
            stderr.contains("[work] playwright.navigation_evaluated_specs: 1"),
            "{relationship}: {stderr}"
        );
        assert!(
            !stderr.contains("[timing] playwright.navigation_lower:"),
            "{relationship}: {stderr}"
        );
    }
}

#[test]
fn fallthrough_uses_the_navigation_default() {
    let plan = plan_for(
        "playwright-fallthrough",
        ".no-mistakes.yml",
        "app/b/page.tsx",
    );
    assert_eq!(selected(&plan), ["e2e/default.spec.ts"], "{plan}");
}

#[test]
fn unknown_conditional_storage_path_warns() {
    let plan = plan_for("playwright-fallthrough", "dynamic.yml", "app/b/page.tsx");
    assert!(
        plan["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|warning| warning["message"]
                .as_str()
                .unwrap()
                .contains("storageState")),
        "{plan}"
    );
}

#[test]
fn navigation_only_defaults_on_reachable_exits() {
    let fixture = "playwright-completion";
    let plan = plan_for(fixture, ".no-mistakes.yml", "app/other/page.tsx");
    assert_eq!(plan["warnings"], json!([]), "{plan}");
    assert_eq!(
        selected(&plan),
        [
            "e2e/break.spec.ts",
            "e2e/continue.spec.ts",
            "e2e/guard.spec.ts",
            "e2e/label-break.spec.ts",
            "e2e/partial.spec.ts",
            "e2e/switch-break.spec.ts",
        ]
    );
    let one = plan_for(fixture, ".no-mistakes.yml", "app/one/page.tsx");
    let tests = selected(&one);
    for name in [
        "if", "switch", "catch", "finally", "nested", "label", "cases", "for", "do", "while",
    ] {
        assert!(
            tests.contains(&format!("e2e/{name}.spec.ts").as_str()),
            "{one}"
        );
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan")
        .join(fixture);
    let output = run(&[
        "playwright",
        "check",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    let check: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(check.get("warnings").is_none(), "{check}");
    assert_eq!(check["routes"][0]["tests"], json!(["e2e/control.spec.ts"]));
}

#[test]
fn storage_state_gap_is_advisory_even_in_error_mode() {
    let plan = plan_for("playwright-fallthrough", "strict.yml", "a.json");
    assert_eq!(
        plan["warnings"][0]["type"], "playwright-storage-state-unresolved",
        "{plan}"
    );
    assert_eq!(
        plan["fallback_reason"],
        "Playwright storageState paths could not be resolved statically"
    );
    let opaque = plan_for("playwright-fallthrough", "opaque.yml", "app/b/page.tsx");
    assert_eq!(
        opaque["warnings"][0]["type"], "playwright-storage-state-unresolved",
        "{opaque}"
    );
    let joined = plan_for("playwright-fallthrough", "joined.yml", "nested/auth.json");
    assert_eq!(joined["warnings"], json!([]), "{joined}");
    assert_eq!(
        selected(&joined),
        ["e2e/control.spec.ts", "e2e/default.spec.ts"],
        "{joined}"
    );
}

#[test]
fn storage_state_opaque_use_warns_and_preserves_written_paths() {
    for config in ["branch.yml", "factory.yml", "spread.yml"] {
        let plan = plan_for("playwright-fallthrough", config, "app/b/page.tsx");
        assert_eq!(plan["warnings"][0]["type"], "playwright-storage-state-unresolved", "{plan}");
    }
    let known = plan_for("playwright-fallthrough", "branch.yml", "a.json");
    assert!(!selected(&known).is_empty(), "{known}");
    let device = plan_for("playwright-fallthrough", "device.yml", "app/b/page.tsx");
    assert_eq!(device["warnings"], json!([]), "{device}");
}

#[test]
fn storage_state_factory_only_widens_possible_state_changes() {
    for source in [
        "app/b/page.tsx", "e2e/control.spec.ts", "README.md", "style.css", "query.sql",
        "package.json", "tsconfig.build.json",
    ] {
        let plan = plan_for("playwright-fallthrough", "factory.yml", source);
        assert_eq!(plan["fallback_triggered"], false, "{source}: {plan}");
        assert!(plan["warnings"].as_array().unwrap().iter().any(|warning| {
            warning["type"] == "playwright-storage-state-unresolved"
        }), "{plan}");
    }
    for path in ["a.json", "session"] {
        let state = plan_for("playwright-fallthrough", "factory.yml", path);
        assert_eq!(state["fallback_triggered"], true, "{state}");
        assert_eq!(state["warnings"][0]["type"], "playwright-storage-state-unresolved");
    }

    let inline = plan_for("playwright-fallthrough", "inline.yml", "a.json");
    assert_eq!(inline["warnings"], json!([]), "{inline}");
    assert_eq!(inline["fallback_triggered"], false, "{inline}");
}

#[test]
fn storage_state_factory_checks_diff_paths_including_deletions() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/playwright-fallthrough");
    for (diff, fallback) in [("source.diff", false), ("delete.diff", true)] {
        let output = run(&[
            "tests", "plan", "playwright", "--full-suite-threshold=off",
            "--root", root.to_str().unwrap(), "--config", "factory.yml",
            "--diff", root.join(diff).to_str().unwrap(), "--json",
        ]);
        assert!(output.status.success(), "{output:?}");
        let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
        assert_eq!(plan["fallback_triggered"], fallback, "{plan}");
        assert_eq!(plan["warnings"][0]["type"], "playwright-storage-state-unresolved");
    }
}

#[test]
fn storage_state_entrypoint_only_widens_whole_state_files() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/playwright-fallthrough");
    for (entrypoint, fallback) in [
        ("a.json", true),
        ("app/b/page.tsx", false),
        ("a.json#unused", false),
    ] {
        let mut args = vec![
            "tests", "plan", "playwright", "--full-suite-threshold=off",
            "--root", root.to_str().unwrap(), "--config", "factory.yml",
            "--entrypoint", entrypoint, "--json",
        ];
        if entrypoint.contains('#') {
            args.push("--symbols");
        }
        let output = run(&args);
        assert!(output.status.success(), "{output:?}");
        let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
        assert_eq!(plan["fallback_triggered"], fallback, "{plan}");
        assert!(plan["warnings"].as_array().unwrap().iter().any(|warning| {
            warning["type"] == "playwright-storage-state-unresolved"
        }), "{plan}");
    }
}
