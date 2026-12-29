// no-mistakes-disable-file test-correspondence: Exercises the CLI through a subprocess.
use std::path::PathBuf;

#[test]
fn filtered_changes_keep_reasons_at_the_full_suite_boundary() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/test-plan/filtered-threshold");
    // Two excluded changes pass the detail limit before the one eligible change.
    let output = crate::common::run(&[
        "tests",
        "plan",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "api/alpha.test.mjs",
        "--changed-file",
        "api/beta.test.mjs",
        "--changed-file",
        "web/math.mjs",
        "--include-glob",
        "web/*.test.mjs",
        "--symbols",
        "--format",
        "json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let evidence = serde_json::json!({
        "selected_tests": plan["selected_tests"],
        "unaccounted_changed_files": plan["unaccounted_changed_files"],
    });
    insta::assert_snapshot!(
        "filtered_threshold",
        serde_json::to_string_pretty(&evidence).unwrap()
    );
}
