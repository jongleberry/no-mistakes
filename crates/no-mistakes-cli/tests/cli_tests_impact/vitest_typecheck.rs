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
