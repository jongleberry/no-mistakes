use std::path::PathBuf;
use std::process::Command;

#[test]
fn effects_cli_preserves_exported_receiver_live_and_copied_acquisitions() {
    for (fixture, entry, expected) in [
        ("exact-fixture", "entry", Vec::<&str>::new()),
        (
            "fixture",
            "entry",
            vec!["other.get", "shared.get", "shared.set"],
        ),
        (
            "fixture",
            "barrel-entry",
            vec!["other.get", "shared.get", "shared.set"],
        ),
    ] {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/value-flow-exported-value-receiver")
            .join(fixture);
        let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args([
                "effects",
                "receiver",
                "--entry",
                &format!("src/{entry}.mts"),
                "--root",
            ])
            .arg(&root)
            .args(["--format", "json"])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let mut callees: Vec<_> = report["callSites"]
            .as_array()
            .unwrap()
            .iter()
            .map(|site| site["callee"].as_str().unwrap())
            .collect();
        callees.sort_unstable();
        assert_eq!(callees, expected, "{fixture}/{entry}: {report:#?}");
    }
}

#[test]
fn call_sites_accepts_one_value_through_a_star() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/factory-call-sites/fixture");
    let query = |file: &str, name: &str| {
        Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["call-sites", file, name, "--root"])
            .arg(&root)
            .args(["--format", "json"])
            .output()
            .unwrap()
    };
    let report = |file, name| {
        let output = query(file, name);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()
    };
    let barrel = report("index.ts", "button");
    assert_eq!(barrel["file"], "index.ts");
    assert_eq!(barrel["callSites"].as_array().unwrap().len(), 2);
    assert_eq!(
        barrel["callSites"],
        report("styles.ts", "button")["callSites"]
    );
    assert_eq!(
        report("index.ts", "client")["callSites"],
        serde_json::json!([])
    );
    for (file, name) in [
        ("conflict.ts", "button"),
        ("index.ts", "missing"),
        ("index.ts", "Size"),
    ] {
        let output = query(file, name);
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("is not a value export"));
    }
}
