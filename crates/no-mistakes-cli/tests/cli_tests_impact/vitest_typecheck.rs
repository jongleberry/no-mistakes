use super::*;

#[test]
fn vitest_typecheck_plans_importers_when_enabled() {
    for (fixture, changed, expected) in [
        (
            "vitest-typecheck",
            "src/index.ts",
            &["tests/count.test-d.ts"][..],
        ),
        (
            "vitest-type-default",
            "src/fern.ts",
            &["src/a.test-d.ts", "src/b.spec-d.mts"],
        ),
        ("vitest-empty-suite", "src/fern.ts", &["src/leaf.unit.ts"]),
        ("vitest-nested", "src/fern.ts", &["src/leaf.unit.ts"]),
    ] {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan")
            .join(fixture);
        let output = run(&[
            "tests",
            "plan",
            "vitest",
            "--root",
            root.to_str().unwrap(),
            "--changed-file",
            changed,
            "--full-suite-threshold=off",
            "--format",
            "json",
        ]);
        assert!(output.status.success(), "{output:?}");
        let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
        assert_eq!(plan["fallback_triggered"], false, "{plan:#}");
        let files = plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["test_file"].as_str().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(files, expected, "{fixture}: {plan:#}");
    }
}

#[test]
fn vitest_typecheck_targets_keep_project_and_independent_exclusions() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/vitest-typecheck-projects");
    let output = run(&[
        "tests",
        "targets",
        "vitest",
        "pkg/count.types.ts",
        "pkg/skip.types.ts",
        "pkg/other.test-d.ts",
        "outside.types.ts",
        "pkg/skip.test.ts",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let tests = report["tests"].as_array().unwrap();
    assert_eq!(tests.len(), 2, "{report:#}");
    for (test, file) in tests.iter().zip(["pkg/count.types.ts", "pkg/skip.test.ts"]) {
        assert_eq!(test["testFile"], file);
        assert_eq!(test["targets"].as_array().unwrap().len(), 1);
        assert_eq!(test["targets"][0]["project"], "contracts");
    }
}

fn typecheck_report(fixture: &str, args: &[&str]) -> serde_json::Value {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan")
        .join(format!("vitest-type-{fixture}"));
    let mut command = vec!["tests"];
    command.extend_from_slice(args);
    command.extend(["--root", root.to_str().unwrap(), "--format", "json"]);
    let output = run(&command);
    assert!(output.status.success(), "{output:?}");
    serde_json::from_str(&stdout(&output)).unwrap()
}

#[test]
fn vitest_typecheck_project_inheritance() {
    for (fixture, file, expected) in [
        ("legacy", "src/value.test-d.ts", "shared"),
        ("modern", "pkg/src/value.test-d.ts", "group (shared)"),
    ] {
        let report = typecheck_report(fixture, &["targets", "vitest", file]);
        let targets = &report["tests"][0]["targets"];
        assert_eq!(targets.as_array().unwrap().len(), 1, "{report:#}");
        assert_eq!(targets[0]["project"], expected, "{report:#}");
    }
}

#[test]
fn vitest_typecheck_project_policy_excludes_generated_files() {
    let report = typecheck_report(
        "policy",
        &[
            "targets",
            "vitest",
            "src/value.test-d.ts",
            "src/generated/skip.test-d.ts",
        ],
    );
    assert_eq!(report["tests"].as_array().unwrap().len(), 1, "{report:#}");
    assert_eq!(report["tests"][0]["testFile"], "src/value.test-d.ts");
}

#[test]
fn vitest_typecheck_project_warns_on_unreadable_enabled() {
    for fixture in ["computed", "json"] {
        let report = typecheck_report(fixture, &["impact", "src/value.ts"]);
        assert!(
            report["warnings"]
                .as_array()
                .unwrap()
                .iter()
                .any(|warning| {
                    warning["type"] == "vitest-suite-unresolved"
                        && warning["message"]
                            .as_str()
                            .unwrap()
                            .contains("test.typecheck")
                }),
            "{fixture}: {report:#}"
        );
    }
}

#[test]
fn vitest_inline_enabled_only_resolves_the_inherited_flag() {
    for (case, unresolved) in [("override", false), ("patterns", true)] {
        let report = typecheck_report(
            case,
            &[
                "plan",
                "vitest",
                "--changed-file",
                "label.ts",
                "--full-suite-threshold=off",
            ],
        );
        let impact = typecheck_report(case, &["impact", "label.ts"]);
        let warnings = impact["warnings"].as_array().unwrap();
        assert_eq!(
            warnings
                .iter()
                .any(|warning| warning["type"] == "vitest-suite-unresolved"),
            unresolved,
            "{report}"
        );
        let selected = report["selected_tests"].as_array().unwrap();
        assert_eq!(selected.len(), usize::from(!unresolved), "{report}");
        if !unresolved {
            assert_eq!(selected[0]["test_file"], "label.test-d.ts");
        }
    }
}

#[test]
fn vitest_setup_only_selects_runtime_tests() {
    for case in ["setup", "setup-named"] {
        let report = typecheck_report(
            case,
            &[
                "plan",
                "vitest",
                "--changed-file",
                "setup.ts",
                "--full-suite-threshold=off",
            ],
        );
        let selected = report["selected_tests"].as_array().unwrap();
        assert_eq!(selected.len(), 1, "{case}: {report}");
        assert_eq!(selected[0]["test_file"], "label.test.ts");
    }
}

#[test]
fn vitest_global_setup_selects_type_tests() {
    for case in ["global", "global-named"] {
        let report = typecheck_report(
            case,
            &[
                "plan",
                "vitest",
                "--changed-file",
                "setup.ts",
                "--full-suite-threshold=off",
            ],
        );
        let selected = report["selected_tests"].as_array().unwrap();
        assert_eq!(selected.len(), 1, "{case}: {report}");
        assert_eq!(selected[0]["test_file"], "label.test-d.ts");
    }
}

#[test]
fn vitest_setup_overlap_respects_runtime_collection() {
    // Each row gives setupFiles (default, explicit) and globalSetup (both).
    let cases = [
        ("runtime.spec.ts", true, true, true),
        ("only.test-d.ts", false, false, true),
        ("excluded.test.ts", false, false, true),
        ("label.test.ts", true, true, true),
        ("__tests__/nested.test-d.ts", false, true, true),
    ];
    for (fixture, explicit) in [
        ("overlap", false),
        ("overlap-named", false),
        ("overlap-explicit", true),
        ("overlap-explicit-named", true),
    ] {
        for changed in ["setup.ts", "global.ts"] {
            let report = typecheck_report(
                fixture,
                &[
                    "plan",
                    "vitest",
                    "--changed-file",
                    changed,
                    "--full-suite-threshold=off",
                ],
            );
            let mut selected = report["selected_tests"]
                .as_array()
                .unwrap()
                .iter()
                .map(|test| test["test_file"].as_str().unwrap())
                .collect::<Vec<_>>();
            let mut expected = cases
                .iter()
                .filter_map(|&(path, default, custom, global)| {
                    let runs = if changed == "global.ts" {
                        global
                    } else if explicit {
                        custom
                    } else {
                        default
                    };
                    runs.then_some(path)
                })
                .collect::<Vec<_>>();
            selected.sort_unstable();
            expected.sort_unstable();
            assert_eq!(selected, expected, "{fixture} {changed}: {report}");
        }
    }
}

fn assert_unread_root_setup(case: &str, via: &str) {
    let report = typecheck_report(
        case,
        &[
            "plan",
            "vitest",
            "--changed-file",
            "setup.ts",
            "--full-suite-threshold=off",
        ],
    );
    // Default discovery also finds a.test.ts. Only the configured patterns find b.unit.ts.
    let selected = report["selected_tests"].as_array().unwrap();
    let files = selected
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        files,
        ["app/tests/a.test.ts", "app/tests/b.unit.ts"],
        "{report}"
    );
    for test in selected {
        assert_eq!(test["reasons"][0]["via"][0], via, "{report}");
    }
}

#[test]
fn vitest_unread_root_keeps_setup_edge() {
    assert_unread_root_setup("unread-root", "vitest-setup");
}

#[test]
fn vitest_unread_root_keeps_named_setup_fallback() {
    assert_unread_root_setup("unread-root-named", "Vitest setup fallback");
}

#[test]
fn vitest_workspace_typecheck_matches_explicit_package_and_keeps_unowned_tests() {
    let args = [
        "plan",
        "vitest",
        "--changed-file",
        "packages/a/index.ts",
        "--full-suite-threshold=off",
    ];
    let root = typecheck_report("workspace", &args);
    let mut explicit_args = args.to_vec();
    explicit_args.extend(["--config", "explicit.yml"]);
    let explicit = typecheck_report("workspace", &explicit_args);
    assert_eq!(root["fallback_triggered"], false, "{root:#}");
    assert_eq!(root["warnings"], serde_json::json!([]));
    assert_eq!(
        explicit["selected_tests"].as_array().unwrap().len(),
        1,
        "{explicit:#}"
    );
    let tests = root["selected_tests"].as_array().unwrap();
    assert_eq!(tests.len(), 2, "{root:#}");
    assert_eq!(tests[0]["test_file"], "packages/a/tests/count.test-d.ts");
    assert_eq!(
        tests[0]["test_file"],
        explicit["selected_tests"][0]["test_file"]
    );
    let target = &tests[0]["targets"][0];
    assert_eq!(target["cwd"], "packages/a");
    assert_eq!(target["config"], "vite.config.ts");
    assert_eq!(
        target["runner_args"],
        serde_json::json!(["--config", "vite.config.ts", "tests/count.test-d.ts"])
    );
    let group = root["execution_targets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|group| group["cwd"] == "packages/a")
        .unwrap();
    assert_eq!(
        group["runner_args"],
        serde_json::json!(["--config", "vite.config.ts"])
    );
    assert_eq!(
        group["test_files"],
        serde_json::json!(["tests/count.test-d.ts"])
    );
    assert_eq!(tests[1]["test_file"], "root.test.ts");
    assert!(tests[1]["targets"][0].get("cwd").is_none());
    assert!(explicit["selected_tests"][0]["targets"][0]
        .get("cwd")
        .is_none());
    let mut mapped = args.to_vec();
    mapped.extend(["--config", "mapped.yml"]);
    assert_eq!(
        typecheck_report("workspace", &mapped)["selected_tests"][0],
        tests[0]
    );
}

#[test]
fn vitest_workspace_typecheck_warns_and_falls_back_for_dynamic_flag() {
    let mut args = vec![
        "plan",
        "vitest",
        "--changed-file",
        "pkg/index.ts",
        "--full-suite-threshold=off",
    ];
    let plan = typecheck_report("workspace-dynamic", &args);
    args.extend(["--config", "explicit.yml"]);
    let explicit = typecheck_report("workspace-dynamic", &args);
    assert_eq!(explicit["warnings"], plan["warnings"]);
    assert_eq!(explicit["fallback_triggered"], true);
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    assert!(
        plan["warnings"].as_array().unwrap().iter().any(|warning| {
            warning["type"] == "test-config-fallback"
                && warning["file"] == "pkg/vite.config.ts"
                && warning["message"]
                    .as_str()
                    .unwrap()
                    .contains("test.typecheck")
        }),
        "{plan:#}"
    );
}

#[test]
fn vitest_workspace_typecheck_respects_root_config() {
    let plan = typecheck_report(
        "workspace-root",
        &[
            "plan",
            "vitest",
            "--changed-file",
            "pkg/index.ts",
            "--full-suite-threshold=off",
        ],
    );
    let tests = plan["selected_tests"].as_array().unwrap();
    assert_eq!(tests.len(), 1, "{plan:#}");
    assert_eq!(tests[0]["test_file"], "pkg/count.test.ts");
    assert_eq!(tests[0]["targets"][0]["config"], "vitest.config.ts");
}

#[test]
fn vitest_workspace_typecheck_keeps_filename_matches_with_a_warning() {
    for (fixture, changed, unmatched, count) in [
        (
            "workspace-multiple",
            "pkg/src/value.ts",
            "pkg/integration/value.test.ts",
            2,
        ),
        (
            "workspace",
            "packages/b/index.ts",
            "packages/b/__tests__/count.test-d.ts",
            1,
        ),
    ] {
        let plan = typecheck_report(
            fixture,
            &[
                "plan",
                "vitest",
                "--changed-file",
                changed,
                "--full-suite-threshold=off",
            ],
        );
        let tests = plan["selected_tests"].as_array().unwrap();
        assert_eq!(tests.len(), count, "{plan:#}");
        assert_eq!(tests[0]["test_file"], unmatched);
        assert!(tests[0]["targets"][0].get("config").is_none(), "{plan:#}");
        assert_eq!(plan["fallback_triggered"], true);
        assert!(
            plan["warnings"].as_array().unwrap().iter().any(|warning| {
                warning["type"] == "vitest-filename-fallback" && warning["file"] == unmatched
            }),
            "{plan:#}"
        );
    }
}

fn package_type_plan(fixture: &str) -> serde_json::Value {
    typecheck_report(
        fixture,
        &[
            "plan",
            "vitest",
            "--changed-file",
            "pkg/value.ts",
            "--full-suite-threshold=off",
        ],
    )
}

#[test]
fn secondary_package_typecheck_warns_for_filename_match() {
    let plan = package_type_plan("secondary");
    assert_eq!(
        plan["selected_tests"][0]["test_file"],
        "pkg/tests/x.test-d.ts"
    );
    assert!(plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|warning| warning["type"] == "vitest-filename-fallback"
            && warning["file"] == "pkg/tests/x.test-d.ts"));
}

#[test]
fn package_project_array_owns_type_tests() {
    let plan = package_type_plan("array");
    let test = &plan["selected_tests"][0];
    assert_eq!(test["test_file"], "pkg/tests/x.test-d.ts");
    assert_eq!(
        test["targets"][0]["config"], "vitest.workspace.ts",
        "{plan}"
    );
    assert_eq!(test["targets"][0]["cwd"], "pkg");
    assert_eq!(
        plan["selected_tests"][1]["test_file"],
        "pkg/tests/y.unit.ts"
    );
}
