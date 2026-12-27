use serde_json::Value;
use std::path::Path;
use std::process::Command;

fn query(args: &[&str]) -> Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/rust-symbol-recall");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(args)
        .args(["--format", "json", "--root"])
        .arg(root)
        .output()
        .expect("run symbol query");
    assert!(output.status.success(), "{output:?}");
    serde_json::from_slice(&output.stdout).expect("JSON report")
}

#[test]
fn receiver_warnings_respect_package_reach_without_guessing_edges() {
    for (name, source) in [
        ("len", "client/src/lib.rs"),
        ("inspect", "ledger/src/record/audit.rs"),
        ("valid", "ledger/src/record/audit.rs"),
    ] {
        let report = query(&["dependents", &format!("ledger/src/record.rs#{name}")]);
        assert_eq!(report["files"], serde_json::json!([]), "{report}");
        let gaps = report["diagnostics"].as_array().expect("diagnostics");
        assert_eq!(gaps.len(), 1, "{report}");
        assert_eq!(gaps[0]["kind"], "unplaced-rust-name");
        assert_eq!(gaps[0]["file"], source);
    }
}

#[test]
fn original_type_reaches_alias_impl_across_files() {
    let file = "ledger/src/aliases.rs";
    for member in ["load", "internal_new"] {
        let sites = query(&["call-sites", file, member]);
        assert_eq!(
            sites["callSites"][0]["file"], "ledger/src/from_record.rs",
            "{sites}"
        );
        let impact = query(&[
            "symbols",
            file,
            "--mode",
            "signature-impact",
            "--symbol",
            member,
        ]);
        assert_eq!(
            impact["productionCallers"][0]["file"], "ledger/src/from_record.rs",
            "{impact}"
        );
    }
    assert_eq!(query(&["dead-exports", file, "load"])["anyDead"], false);
}

#[test]
fn inline_aliases_resolve_in_their_declaring_modules() {
    for (file, expected, unrelated) in [
        ("record", "ledger/src/first.rs", "ledger/src/second.rs"),
        ("archive", "ledger/src/second.rs", "ledger/src/first.rs"),
    ] {
        let report = query(&["dependents", &format!("ledger/src/{file}.rs#open")]);
        let files = report["files"].as_array().expect("files");
        assert!(files.iter().any(|f| f["path"] == expected), "{report}");
        assert!(!files.iter().any(|f| f["path"] == unrelated), "{report}");
    }
}

#[test]
fn constant_pattern_keeps_callers_despite_associated_function_name() {
    let report = query(&["dependents", "ledger/src/collisions.rs#STEP"]);
    assert!(
        report["files"]
            .as_array()
            .expect("files")
            .iter()
            .any(|f| f["path"] == "ledger/src/use_scale.rs"),
        "{report}"
    );
}

#[test]
fn conditional_alias_keeps_each_configurations_owner() {
    for file in ["record", "archive"] {
        let report = query(&["dependents", &format!("ledger/src/{file}.rs#open")]);
        let files = report["files"].as_array().expect("files");
        assert!(
            files.iter().any(|f| f["path"] == "ledger/src/connect.rs"),
            "{report}"
        );
    }
}
