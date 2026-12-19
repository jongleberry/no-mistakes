use no_mistakes::codebase::rules::vitest_test_correspondence::RULE_ID;
use no_mistakes::codebase::ts_resolver::normalize_path;
use std::path::Path;
use std::process::Command;

#[test]
fn testing_rules_adapter_and_cli_preserve_contracts() {
    let repo_root = normalize_path(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."));
    let fail = repo_root.join("test-cases/rules/vitest-test-correspondence/fixture/fail");

    let cli_output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&fail)
        .args(["--format", "json", "--jobs", "1"])
        .output()
        .expect("run no-mistakes check on vitest-test-correspondence fail fixture");
    assert_eq!(cli_output.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&cli_output.stdout).unwrap();
    assert_eq!(
        report,
        serde_json::json!({
            "advisories": [],
            "codebase": [],
            "integration": [],
            "queues": [],
            "react": [],
            "rules": [{
                "file": "backend/modules/format/index.test.mts",
                "line": 1,
                "message": "backend/modules/format/index.test.mts: no corresponding source file found",
                "rule": RULE_ID,
            }],
            "skills": [{ "name": "testing-rules", "rules": [RULE_ID] }],
            "warnings": [],
        })
    );
}
