// no-mistakes-disable-file test-correspondence: CLI subprocess tests exercise the compiled no-mistakes binary.
use crate::common::run;
use serde_json::Value;
use std::path::PathBuf;

fn invoke(framework: &[&str], changed: &str, extra: &[&str]) -> std::process::Output {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/test-plan/threshold");
    let mut args = vec!["tests", "plan"];
    args.extend_from_slice(framework);
    args.extend(["--root", root.to_str().unwrap(), "--changed-file", changed]);
    args.extend_from_slice(extra);
    run(&args)
}

fn plan(framework: &[&str], changed: &str, extra: &[&str]) -> Vec<u8> {
    let result = invoke(framework, changed, extra);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    result.stdout
}

#[test]
fn threshold_preserves_exact_boundary_and_disabled_bytes() {
    for framework in [&["vitest"][..], &[]] {
        let detailed = plan(framework, "subset.ts", &[]);
        for value in ["off", "2", "10%"] {
            assert_eq!(
                plan(framework, "subset.ts", &["--full-suite-threshold", value]),
                detailed
            );
        }
        let wide = plan(framework, "shared.ts", &["--full-suite-threshold", "off"]);
        assert_eq!(
            plan(framework, "shared.ts", &["--full-suite-threshold", "100%"]),
            wide
        );
        let result: Value = serde_json::from_slice(&wide).unwrap();
        assert_eq!(result["selected_tests"].as_array().unwrap().len(), 21);
        for value in ["1", "9%"] {
            let bytes = plan(framework, "subset.ts", &["--full-suite-threshold", value]);
            let result: Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(result["fallback_triggered"], true);
            let reason = result["fallback_reason"].as_str().unwrap();
            assert!(
                reason.contains("2 of 21") && reason.contains(value),
                "{reason}"
            );
        }
    }
}

#[test]
fn threshold_counts_files_after_limits_and_filters() {
    let args = ["--include-glob", "case-0[1-3].test.ts"];
    let bytes = plan(&["vitest"], "shared.ts", &args);
    let result: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(result["selected_tests"].as_array().unwrap().len(), 3);
    let mut explicit = args.to_vec();
    explicit.extend(["--full-suite-threshold", "50%"]);
    let bytes = plan(&["vitest"], "shared.ts", &explicit);
    let result: Value = serde_json::from_slice(&bytes).unwrap();
    assert!(result["fallback_reason"]
        .as_str()
        .unwrap()
        .contains("3 of 3"));
    let limited = |value| {
        plan(
            &["vitest"],
            "shared.ts",
            &["--limit-files", "2", "--full-suite-threshold", value],
        )
    };
    assert_eq!(limited("2"), limited("off"));
}

#[test]
fn threshold_wide_plan_has_no_individual_evidence() {
    let bytes = plan(&["vitest"], "shared.ts", &["--include-comment"]);
    let result: Value = serde_json::from_slice(&bytes).unwrap();
    insta::assert_snapshot!(
        "wide_test_plan",
        serde_json::to_string_pretty(&result).unwrap()
    );
    for format in ["paths", "commands"] {
        let out = invoke(&["vitest"], "shared.ts", &["--format", format]);
        assert!(!out.status.success());
        assert!(String::from_utf8_lossy(&out.stderr).contains("Run the full suite"));
    }
    for value in ["-1", "101%", "half", "0.5"] {
        assert!(
            !invoke(&["vitest"], "shared.ts", &["--full-suite-threshold", value])
                .status
                .success()
        );
    }
}

#[test]
fn threshold_counts_transitive_and_direct_owners() {
    let root = crate::common::fixture("vitest-barrel-initialization");
    let out = run(&[
        "tests",
        "plan",
        "vitest",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "src/label.ts",
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let transitive: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(transitive["fallback_reason"]
        .as_str()
        .unwrap()
        .contains("Selected 30 of 44"));

    let bytes = plan(&["vitest"], "shared.ts", &["--direct-test-owner"]);
    let direct: Value = serde_json::from_slice(&bytes).unwrap();
    assert!(direct["fallback_reason"]
        .as_str()
        .unwrap()
        .contains("Selected 21 of 21"));
}

#[test]
fn threshold_uses_cargo_inline_tests_in_the_suite_size() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/test-plan/cargo-mounted-children");
    let out = run(&[
        "tests",
        "plan",
        "cargo",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "kite/src/lib.rs",
        "--full-suite-threshold",
        "0",
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let result: Value = serde_json::from_slice(&out.stdout).unwrap();
    let reason = result["fallback_reason"].as_str().unwrap();
    assert!(reason.contains("of 4 tests"), "{reason}");
}
