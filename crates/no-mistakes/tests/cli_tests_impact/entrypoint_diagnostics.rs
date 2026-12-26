use super::{fixture, run, stdout};
use serde_json::{json, Value};

#[test]
fn planning_entrypoint_diagnostics_preserve_valid_unreferenced_exports() {
    let root = fixture("tests-impact-diff");
    for command in ["plan", "impact"] {
        let mut args = vec![
            "tests",
            command,
            "--root",
            root.to_str().unwrap(),
            "--symbols",
            "--json",
        ];
        if command == "plan" {
            args.push("--entrypoint");
        }
        for (entry, warning) in [
            ("unrelated.mts", None),
            ("unrelated.mts#orphan", None),
            ("unrelated.mts#orphna", Some("unresolved-entrypoint-symbol")),
            ("unreltaed.mts", Some("unknown-changed-file")),
        ] {
            let mut query = args.clone();
            query.push(entry);
            let output = run(&query);
            assert!(output.status.success(), "{query:?}: {output:?}");
            let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
            assert_eq!(plan["selected_tests"], json!([]), "{query:?}");
            let warnings = &plan["warnings"];
            if let Some(kind) = warning {
                assert_eq!(warnings[0]["type"], kind, "{plan}");
                assert!(warnings.to_string().contains(entry), "{plan}");
            } else {
                assert_eq!(warnings, &json!([]), "{query:?}");
            }
        }
    }
}

#[test]
fn planning_entrypoint_diagnostics_distinguish_framework_scope_from_unknown_export() {
    let root = fixture("tests-impact-diff");
    let output = run(&[
        "tests",
        "plan",
        "vitest",
        "--root",
        root.to_str().unwrap(),
        "--symbols",
        "--entrypoint",
        "unrelated.mts#orphan",
        "--json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(
        plan["warnings"][0]["type"], "unsupported-entrypoint-symbol",
        "{plan}"
    );
    assert!(plan["warnings"][0]["message"]
        .as_str()
        .unwrap()
        .contains("unrelated.mts#orphan"));
}

#[test]
fn planning_live_why_distinguishes_unrelated_and_missing_paths() {
    let root = fixture("tests-impact-diff");
    let query = |test: &str, changed: &str| {
        run(&[
            "tests",
            "why",
            test,
            "--root",
            root.to_str().unwrap(),
            "--changed",
            changed,
            "--format",
            "json",
        ])
    };
    let clean = query("a.test.mts", "unrelated.mts");
    assert!(clean.status.success(), "{clean:?}");
    assert_eq!(stdout(&clean).trim(), "{}");
    for output in [
        query("typo.test.mts", "c.mts"),
        query("a.test.mts", "typo.mts"),
    ] {
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("not a file: typo"), "{stderr}");
    }
}
