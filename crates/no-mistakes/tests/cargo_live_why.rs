// no-mistakes-disable-file test-correspondence: CLI subprocess exercises the compiled binary
use crate::common::{run, stdout};
use std::path::PathBuf;

#[test]
fn cargo_live_why_matches_saved_selection_and_fallback() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/test-plan");
    let root = base.join("cargo-why");
    for (changed, saved, edge) in [
        ("src/lib.rs", "cargo-why-lib.rs.json", "rust"),
        ("Cargo.toml", "cargo-why-Cargo.toml.json", "cargo fallback"),
    ] {
        let explain = |test: &str, flag: &str, value: &str| {
            let output = run(&[
                "tests",
                "why",
                test,
                "--root",
                root.to_str().unwrap(),
                "--changed",
                changed,
                flag,
                value,
                "--format",
                "json",
            ]);
            assert!(output.status.success(), "{output:?}");
            stdout(&output)
        };
        let live = explain("tests/probe.rs", "--framework", "cargo");
        assert_eq!(
            live,
            explain(
                "tests/probe.rs",
                "--plan",
                base.join(saved).to_str().unwrap()
            )
        );
        let steps: serde_json::Value = serde_json::from_str(&live).unwrap();
        assert_eq!(steps[changed][0]["via"], edge);
        if edge == "rust" {
            let empty = explain("tests/other.rs", "--framework", "cargo");
            assert_eq!(
                serde_json::from_str::<serde_json::Value>(&empty).unwrap(),
                serde_json::json!({})
            );
        }
    }
}

#[test]
fn cargo_live_why_names_unparseable_source() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/test-plan/cargo-why-invalid");
    let output = run(&[
        "tests",
        "why",
        "tests/probe.rs",
        "--framework",
        "cargo",
        "--root",
        root.to_str().unwrap(),
        "--changed",
        "src/lib.rs",
    ]);
    assert!(output.status.success(), "{output:?}");
    assert!(stdout(&output).contains("`src/lib.rs` could not be parsed statically at line 1"));
}

#[test]
fn cargo_live_why_reports_disabled_target() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/cargo-external-targets");
    let test = "shared/tests/disabled.rs";
    let output = run(&[
        "tests",
        "why",
        test,
        "--root",
        root.to_str().unwrap(),
        "--framework",
        "cargo",
        "--changed",
        test,
    ]);
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        error.contains("cargo-target-unresolved") && error.contains(test),
        "{error}"
    );
}
