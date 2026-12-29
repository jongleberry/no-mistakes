use crate::common::{run, stdout};
use serde_json::Value;
use std::path::Path;

fn query(args: &[&str]) -> Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/symbols/python-method-receivers");
    let mut full = vec!["--lock-timeout", "0"];
    full.extend(args);
    full.extend(["--root", root.to_str().unwrap(), "--format", "json"]);
    let output = run(&full);
    let error = String::from_utf8_lossy(&output.stderr);
    serde_json::from_str(&stdout(&output)).unwrap_or_else(|_| panic!("{args:?}: {error}"))
}

#[test]
fn python_method_dependents_report_proven_receivers_and_unproven_calls() {
    let report = query(&["dependents", "cart.py#Cart.total"]);
    let files: Vec<_> = report["files"]
        .as_array()
        .expect("files")
        .iter()
        .map(|row| row["path"].as_str().unwrap())
        .collect();
    assert_eq!(
        files,
        vec!["alias.py", "prime.py", "reexported.py", "shop.py"],
        "{report}"
    );
    let diagnostics = report["diagnostics"].as_array().expect("diagnostics");
    assert_eq!(diagnostics.len(), 2, "{report}");
    assert_eq!(diagnostics[0]["kind"], "unproven-python-receiver");
    assert_eq!(diagnostics[0]["file"], "loose.py");
    assert_eq!(diagnostics[0]["line"], 2);
    assert_eq!(diagnostics[0]["candidates"][0], "cart.py");
    assert_eq!(diagnostics[1]["kind"], "unproven-python-receiver");
    assert_eq!(diagnostics[1]["file"], "returned.py");
    assert_eq!(diagnostics[1]["line"], 10);
    assert_eq!(diagnostics[1]["candidates"][0], "cart.py");
}

#[test]
fn python_method_dependents_without_calls_have_no_receiver_diagnostic() {
    let report = query(&["dependents", "cart.py#Cart.unused"]);
    assert_eq!(report["files"].as_array().unwrap().len(), 0, "{report}");
    assert_eq!(
        report["diagnostics"].as_array().unwrap().len(),
        0,
        "{report}"
    );
}

#[test]
fn python_method_call_sites_report_proven_receivers_and_unproven_calls() {
    let report = query(&["call-sites", "cart.py", "Cart.total"]);
    let sites: Vec<_> = report["callSites"]
        .as_array()
        .expect("callSites")
        .iter()
        .map(|row| (row["file"].as_str().unwrap(), row["line"].as_u64().unwrap()))
        .collect();
    assert_eq!(
        sites,
        vec![
            ("alias.py", 5),
            ("prime.py", 6),
            ("reexported.py", 6),
            ("shop.py", 6),
        ],
        "{report}"
    );
    assert_eq!(report["partial"], true, "{report}");
    let gaps = report["incompleteFiles"]
        .as_array()
        .expect("incompleteFiles");
    assert_eq!(gaps.len(), 2, "{report}");
    assert_eq!(gaps[0]["file"], "loose.py");
    assert_eq!(gaps[0]["line"], 2);
    assert_eq!(gaps[1]["file"], "returned.py");
    assert_eq!(gaps[1]["line"], 10);
}
