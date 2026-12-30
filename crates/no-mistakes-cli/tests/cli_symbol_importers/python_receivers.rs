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
        vec![
            "alias.py",
            "bases.py",
            "bindings.py",
            "definitions.py",
            "prime.py",
            "reexported.py",
            "shadow.py",
            "shop.py",
        ],
        "{report}"
    );
    let diagnostics = report["diagnostics"].as_array().expect("diagnostics");
    let rows: Vec<_> = diagnostics
        .iter()
        .map(|row| (row["file"].as_str().unwrap(), row["line"].as_u64().unwrap()))
        .collect();
    assert_eq!(
        rows,
        vec![
            ("alias.py", 14),
            ("bases.py", 21),
            ("bases.py", 26),
            ("bases.py", 39),
            ("bases.py", 65),
            ("bindings.py", 9),
            ("bindings.py", 16),
            ("bindings.py", 22),
            ("bindings.py", 28),
            ("bindings.py", 35),
            ("bindings.py", 44),
            ("bindings.py", 52),
            ("bindings.py", 59),
            ("bindings.py", 65),
            ("bindings.py", 71),
            ("bindings.py", 77),
            ("bindings.py", 83),
            ("bindings.py", 90),
            ("bindings.py", 99),
            ("bindings.py", 112),
            ("external_use.py", 6),
            ("loose.py", 2),
            ("nonlocal_rebind.py", 12),
            ("returned.py", 10),
            ("shop.py", 15),
            ("shop.py", 29),
        ],
        "{report}"
    );
    assert!(diagnostics
        .iter()
        .all(|row| row["kind"] == "unproven-python-receiver"));
    assert!(diagnostics
        .iter()
        .all(|row| row["candidates"][0] == "cart.py"));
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
            ("bases.py", 9),
            ("bindings.py", 84),
            ("definitions.py", 12),
            ("prime.py", 6),
            ("reexported.py", 6),
            ("shadow.py", 13),
            ("shop.py", 6),
        ],
        "{report}"
    );
    assert_eq!(report["partial"], true, "{report}");
    let gaps = report["incompleteFiles"]
        .as_array()
        .expect("incompleteFiles");
    let rows: Vec<_> = gaps
        .iter()
        .map(|row| (row["file"].as_str().unwrap(), row["line"].as_u64().unwrap()))
        .collect();
    assert_eq!(
        rows,
        vec![
            ("alias.py", 14),
            ("bases.py", 21),
            ("bases.py", 26),
            ("bases.py", 39),
            ("bases.py", 65),
            ("bindings.py", 9),
            ("bindings.py", 16),
            ("bindings.py", 22),
            ("bindings.py", 28),
            ("bindings.py", 35),
            ("bindings.py", 44),
            ("bindings.py", 52),
            ("bindings.py", 59),
            ("bindings.py", 65),
            ("bindings.py", 71),
            ("bindings.py", 77),
            ("bindings.py", 83),
            ("bindings.py", 90),
            ("bindings.py", 99),
            ("bindings.py", 112),
            ("external_use.py", 6),
            ("loose.py", 2),
            ("nonlocal_rebind.py", 12),
            ("returned.py", 10),
            ("shop.py", 15),
            ("shop.py", 29),
        ],
        "{report}"
    );
}
