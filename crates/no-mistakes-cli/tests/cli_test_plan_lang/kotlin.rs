use crate::common::{run, stdout};
use std::path::Path;

#[test]
fn kotlin_commands_warn_only_for_requested_uncertain_tasks() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/napi/kotlin-orchard"),
    );
    for (package, task, warn) in [
        ("grove", "jvmTest", false),
        ("mill", "desktopTest", false),
        ("shed", "test", true),
        ("field", "test", true),
        ("basket", "test", true),
        ("press", "test", true),
    ] {
        let file = format!("{package}/src/commonTest/kotlin/PearTest.kt");
        for mode in ["plan", "targets"] {
            let mut args = vec![
                "tests",
                mode,
                "kotlin",
                "--root",
                root.to_str().unwrap(),
                "--format",
                "commands",
            ];
            if mode == "plan" {
                args.push("--changed-file");
            }
            args.push(&file);
            let output = run(&args);
            let err = String::from_utf8_lossy(&output.stderr);
            assert!(output.status.success(), "{err}");
            assert_eq!(
                stdout(&output).trim(),
                format!("gradle -p {package} {task} --tests PearTest")
            );
            assert_eq!(
                err.contains("Cannot determine a unique JVM test task"),
                warn,
                "{err}"
            );
        }
    }
}

#[test]
fn kotlin_extension_candidates_respect_visibility_and_member_arity() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/napi/kotlin-extensions");
    let root = root.canonicalize().unwrap();
    let plan = |file: &str| {
        let output = run(&[
            "tests",
            "plan",
            "kotlin",
            "--root",
            root.to_str().unwrap(),
            "--changed-file",
            file,
            "--full-suite-threshold",
            "off",
            "--format",
            "json",
        ]);
        assert!(output.status.success(), "{output:?}");
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()
    };
    let changed = plan("paint/Tint.kt");
    assert_eq!(changed["fallback_triggered"], false, "{changed}");
    let tests = changed["selected_tests"].as_array().unwrap();
    let names: Vec<_> = tests
        .iter()
        .map(|t| t["test_file"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "mixed/AliasTest.kt",
            "mixed/CompanionTest.kt",
            "mixed/InfixTest.kt",
            "mixed/ObjectTest.kt",
            "mixed/OverloadTest.kt",
            "mixed/StarTest.kt",
            "other/TintTest.kt",
            "paint/StrokeTest.kt",
        ]
    );
    for test in tests {
        let file = test["test_file"].as_str().unwrap();
        // The companion import already reaches its enclosing class.
        if matches!(file, "other/TintTest.kt" | "mixed/CompanionTest.kt") {
            assert_eq!(test["confidence"], "high");
        } else {
            assert_eq!(test["confidence"], "low", "{test}");
            assert!(test["reasons"][0]["via"]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v == "possible-kotlin-extension"));
        }
    }
    assert_eq!(plan("paint/Stroke.kt")["fallback_triggered"], true);
}

#[test]
fn kotlin_extension_candidates_keep_module_confidence_and_both_reasons() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/napi/kotlin-extension-fallback")
        .canonicalize()
        .unwrap();
    let output = run(&[
        "tests",
        "plan",
        "kotlin",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "src/main/kotlin/Strings.kt",
        "--full-suite-threshold",
        "off",
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let plan: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let tests = plan["selected_tests"].as_array().unwrap();
    assert_eq!(tests.len(), 2);
    assert!(
        tests.iter().all(|test| test["confidence"] == "high"),
        "{tests:?}"
    );
    let caller = tests
        .iter()
        .find(|test| test["test_file"] == "src/test/kotlin/InitialTest.kt")
        .unwrap();
    let reasons = caller["reasons"].as_array().unwrap();
    for via in ["native source fallback", "possible-kotlin-extension"] {
        assert!(reasons.iter().any(|r| r["via"][0] == via), "{caller}");
    }
}
