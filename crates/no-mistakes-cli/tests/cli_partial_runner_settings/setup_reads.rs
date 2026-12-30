// no-mistakes-disable-file test-correspondence: CLI test exercises the compiled binary
use super::{setup_write_plan, Command, Path, Value};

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
