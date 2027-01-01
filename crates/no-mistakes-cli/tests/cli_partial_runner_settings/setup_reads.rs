// no-mistakes-disable-file test-correspondence: CLI test exercises the compiled binary
use super::{setup_write_plan, setup_write_report, Command, Path, Value};

#[test]
fn setup_reads_keep_plans_and_rules_exact() {
    for runner in ["jest", "vitest"] {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan")
            .join(format!("partial-{runner}-setup-writes"));
        for form in ["resolve", "join", "read"] {
            for command in [
                vec!["tests", "plan", runner, "--changed-file", "b.js"],
                vec!["check"],
            ] {
                let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
                    .args(&command)
                    .arg("--root")
                    .arg(&root)
                    .args(["--config", &format!("{form}.yml"), "--format", "json"])
                    .output()
                    .unwrap();
                let report: Value = serde_json::from_slice(&output.stdout).unwrap();
                assert!(output.status.success(), "{runner} {form} {report}");
                if command[0] == "check" {
                    assert_eq!(
                        report["rules"],
                        serde_json::json!([]),
                        "{runner} {form} {report}"
                    );
                } else {
                    for key in ["warnings", "selected_tests"] {
                        assert_eq!(
                            report[key],
                            serde_json::json!([]),
                            "{runner} {form} {report}"
                        );
                    }
                }
            }
            assert_eq!(
                setup_write_plan(runner, form, "a.js")[0]["test_file"],
                "case.test.js",
                "{runner} {form}"
            );
        }
    }
}

#[test]
fn setup_reads_still_detect_writes_and_unknown_extensions() {
    for runner in ["jest", "vitest"] {
        for form in ["list", "assign", "pass"] {
            let tests = setup_write_plan(runner, form, "b.js");
            assert_eq!(
                tests[0]["test_file"], "case.test.js",
                "{runner} {form} {tests}"
            );
        }
    }
    for (runner, form, file) in [
        ("vitest", "first-setupFiles", "theme.css"),
        ("vitest", "first-globalSetup", "theme.css"),
        ("vitest", "setupFiles-push", "theme.css"),
        ("jest", "spread", "data.custom"),
        ("jest", "spread", "README.md"),
    ] {
        let tests = setup_write_plan(runner, form, file);
        assert_eq!(
            tests[0]["test_file"], "case.test.js",
            "{runner} {form} {file} {tests}"
        );
    }
}

#[test]
fn jest_setup_gaps_respect_module_extensions() {
    for form in ["list", "assign", "pass"] {
        let plan = setup_write_report("jest", form, "README.md");
        assert_eq!(plan["fallback_triggered"], false, "{plan}");
        assert_eq!(plan["fallback_reason"], Value::Null);
        assert!(plan["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["type"] == "test-config-fallback"));
        let module = setup_write_report("jest", form, "b.js");
        assert_eq!(module["fallback_triggered"], true, "{module}");
    }
    for (form, file) in [("extensions", "data.custom"), ("spread", "README.md")] {
        let plan = setup_write_report("jest", form, file);
        assert_eq!(plan["fallback_triggered"], true, "{plan}");
    }
}

#[test]
fn vitest_setup_warnings_leave_fallback_to_the_owner_selection() {
    let unrelated = super::report("vitest", "setupFiles-import", "README.md", None);
    assert_eq!(unrelated["fallback_triggered"], false, "{unrelated}");
    assert_eq!(unrelated["fallback_reason"], Value::Null);
    assert!(unrelated["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["type"] == "test-config-fallback"));

    let setup = setup_write_report("vitest", "helper", "b.js");
    assert_eq!(setup["fallback_triggered"], true, "{setup}");
    assert_eq!(setup["selected_tests"][0]["test_file"], "case.test.js");
}

fn external_setup(field: &str) {
    let plan = |file| super::report("vitest", "external-setup", file, Some(field));
    let changed = plan("shared/setup.ts");
    assert_eq!(changed["fallback_triggered"], true, "{changed}");
    let tests = changed["selected_tests"].as_array().unwrap();
    assert_eq!(tests.len(), 1, "{changed}");
    assert_eq!(tests[0]["test_file"], "owner/owner.test.ts");
    for file in ["shared/README.md", "shared/types.d.ts", "shared/data.yml"] {
        let unrelated = plan(file);
        assert_eq!(unrelated["fallback_triggered"], false, "{unrelated}");
        assert_eq!(unrelated["selected_tests"], serde_json::json!([]));
    }
}

#[test]
fn external_setup_files_select_only_the_owner() {
    external_setup("setupFiles");
    external_setup("direct-setupFiles");
}

#[test]
fn external_global_setup_selects_only_the_owner() {
    external_setup("globalSetup");
    external_setup("direct-globalSetup");
}

#[test]
fn external_setup_url_keeps_only_its_target() {
    let plan = |file| super::report("vitest", "external-setup", file, Some("anchored"));
    let unrelated = plan("shared/other.ts");
    assert_eq!(unrelated["fallback_triggered"], false, "{unrelated}");
    assert_eq!(unrelated["selected_tests"], serde_json::json!([]));
    let changed = plan("shared/setup.ts");
    assert_eq!(
        changed["selected_tests"][0]["test_file"],
        "owner/owner.test.ts"
    );
}
