use serde_json::Value;
use std::path::PathBuf;
use std::process::Command;

fn run(case: &str, args: &[&str], format: &str, code: i32) -> (Value, String) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/incomplete-edits")
        .join(case);
    let project = super::saved_fixture::materialize_path(&root);
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(args)
        .arg("--root")
        .arg(project.path())
        .args(["--format", format, "--lock-timeout", "0"])
        .output()
        .unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(code), "{args:?}: {stderr}");
    let report = if output.stdout.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&output.stdout).unwrap()
    };
    (report, stderr)
}

#[test]
fn incomplete_edits_preserve_recovered_imports_and_warn_about_missing_edges() {
    for case in ["clean", "recovered", "broken"] {
        for args in [["dependencies", "mix.ts"], ["dependents", "hue.ts"]] {
            let (report, stderr) = run(case, &args, "json", 0);
            assert_eq!(
                report["files"].as_array().unwrap().is_empty(),
                case == "broken",
                "{case} {args:?}: {report}"
            );
            if case == "clean" {
                assert_eq!(report["diagnostics"], serde_json::json!([]));
            } else {
                assert_eq!(report["diagnostics"][0]["kind"], "source-parse-error");
                assert_eq!(report["diagnostics"][0]["file"], "mix.ts");
                assert!(stderr.contains("warning: mix.ts"));
            }
        }
        let plan = ["tests", "plan", "vitest", "--changed-file", "hue.ts"];
        for (args, field) in [
            (plan.as_slice(), "selected_tests"),
            (&["impacted-checks", "hue.ts"], "checks"),
        ] {
            let (report, _) = run(case, args, "json", 0);
            // One of two tests stays within the default full-suite threshold.
            let rows = report[field].as_array().unwrap();
            assert_eq!(
                rows.len(),
                usize::from(case != "broken"),
                "{case} {args:?}: {report}"
            );
            if case != "broken" {
                let selected = if field == "checks" {
                    &rows[0]["files"][0]
                } else {
                    &rows[0]["test_file"]
                };
                assert_eq!(selected, "mix.test.ts");
            }
            assert_eq!(report["fallback_triggered"], false);
            if case == "clean" {
                assert_eq!(report["warnings"], serde_json::json!([]));
            } else {
                assert_eq!(report["warnings"][0]["file"], "mix.ts");
                assert_eq!(report["warnings"][0]["type"], "source-parse-error");
            }
            if case == "broken" {
                let (output, stderr) = run(case, args, "paths", 0);
                assert!(output.is_null());
                assert!(stderr.contains("warning: mix.ts"));
            }
        }
    }
}

#[test]
fn incomplete_edits_keep_valid_siblings_and_fail_the_request() {
    for (case, good, bad, name) in [
        ("broken", "hue.ts", "mix.ts", "hue"),
        ("javascript", "mist.js", "fog.js", "mist"),
    ] {
        let (report, stderr) = run(case, &["symbols", bad, good], "json", 2);
        assert_eq!(report["files"][0]["path"], good);
        assert_eq!(report["files"][0]["exports"][0]["name"], name);
        assert_eq!(report["unanalyzed"][0]["file"], bad);
        assert!(stderr.contains(bad));
        let (report, stderr) = run(case, &["symbols", bad], "json", 2);
        assert!(report.is_null());
        assert!(stderr.contains("syntax error"));
    }
}
