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
fn kotlin_extension_candidates_respect_visibility_and_keep_member_calls() {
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
            "mixed/MemberTest.kt",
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

#[test]
fn kotlin_extension_candidates_keep_shadowed_receivers_and_cross_source_roots() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/napi/kotlin-member-resolution")
        .canonicalize()
        .unwrap();
    let plan = |file: &str| {
        let result = run(&[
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
        assert!(result.status.success(), "{result:?}");
        let plan: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(plan["fallback_triggered"], false, "{plan}");
        plan["selected_tests"].as_array().unwrap().clone()
    };
    let tests = plan("lib/Brushes.kt");
    let paths: Vec<_> = tests
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect();
    assert_eq!(
        paths,
        [
            "app/ImportedTest.kt",
            "app/PeerTest.kt",
            "app/StarTest.kt",
            "lib/BorderTest.kt",
            "lib/CatchTest.kt",
            "lib/ConfirmedTest.kt",
            "lib/DestructureTest.kt",
            "lib/DifferentTest.kt",
            "lib/FactoryTest.kt",
            "lib/FrameTest.kt",
            "lib/LambdaTest.kt",
            "lib/LiteralTest.kt",
            "lib/LoopTest.kt",
            "lib/MemberTest.kt",
            "lib/NestedTest.kt",
            "lib/NullableTest.kt",
            "lib/OverrideTest.kt",
            "lib/PrivateTest.kt",
            "lib/PropertyTest.kt",
            "lib/WhenTest.kt",
        ]
    );
    for test in tests {
        if test["test_file"] != "lib/ConfirmedTest.kt" {
            assert_eq!(test["confidence"], "low", "{test}");
            assert_eq!(test["reasons"][0]["via"][0], "possible-kotlin-extension");
        }
    }
    let unrelated = plan("lib/Other.kt");
    assert_eq!(unrelated.len(), 1);
    assert_eq!(unrelated[0]["test_file"], "lib/OtherTest.kt");

    // Possible callers belong only to plans. The confirmed import remains
    // the sole reverse dependency and the only use of Palette.
    for mut args in [
        vec!["dependents", "lib/Brushes.kt"],
        vec!["call-sites", "lib/Brushes.kt", "Palette"],
    ] {
        args.extend(["--root", root.to_str().unwrap(), "--format", "paths"]);
        let result = run(&args);
        assert!(result.status.success(), "{result:?}");
        assert_eq!(stdout(&result).trim(), "lib/ConfirmedTest.kt");
    }
}

#[test]
fn kotlin_implicit_extensions_keep_possible_callers_without_fallback() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/napi/kotlin-implicit")
        .canonicalize()
        .unwrap();
    let result = run(&[
        "tests",
        "plan",
        "kotlin",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "paint/Tools.kt",
        "--full-suite-threshold",
        "off",
        "--format",
        "json",
    ]);
    assert!(result.status.success(), "{result:?}");
    let plan: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    let tests = plan["selected_tests"].as_array().unwrap();
    let files: Vec<_> = tests
        .iter()
        .map(|t| t["test_file"].as_str().unwrap())
        .collect();
    assert_eq!(
        files,
        [
            "checks/ConfirmedTest.kt",
            "checks/PropertyTest.kt",
            "checks/ReferenceTest.kt",
            "paint/AdditionTest.kt",
            "paint/BoundTest.kt",
            "paint/ImplicitTest.kt",
            "paint/OperatorsTest.kt",
        ]
    );
    assert_eq!(tests[0]["confidence"], "high");
    for test in &tests[1..] {
        assert_eq!(test["confidence"], "low", "{test}");
        assert_eq!(test["reasons"][0]["via"][0], "possible-kotlin-extension");
    }
}
