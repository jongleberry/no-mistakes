use super::call_val;
use no_mistakes_invocation::RepoPath;
use std::path::{Path, PathBuf};

fn fixture_root() -> PathBuf {
    RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/symbols/python-method-receivers",
    )
}

#[test]
fn python_receiver_call_sites_are_exact_and_unproven_calls_are_partial() {
    let root = fixture_root();
    let report = call_val(&root, "cart.py", "Cart.total");
    let sites = report["callSites"].as_array().expect("callSites");
    let rows: Vec<_> = sites
        .iter()
        .map(|row| (row["file"].as_str().unwrap(), row["line"].as_u64().unwrap()))
        .collect();
    assert_eq!(
        rows,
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
    assert!(sites.iter().all(|row| row["referenceOnly"] == true));
    assert_eq!(report["partial"], true);
    let gaps = report["incompleteFiles"].as_array().unwrap();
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
        ]
    );
    assert!(gaps
        .iter()
        .all(|row| row["reason"] == "unproven-python-receiver"));
}

#[test]
fn python_receiver_method_with_no_calls_is_not_partial() {
    let root = fixture_root();
    let report = call_val(&root, "cart.py", "Cart.unused");
    assert_eq!(report["callSites"].as_array().unwrap().len(), 0);
    assert_eq!(report["partial"], false);
    assert_eq!(report["incompleteFiles"].as_array().unwrap().len(), 0);
}

#[test]
fn python_receiver_call_sites_are_partial_without_a_proven_receiver() {
    let root = fixture_root();
    let report = call_val(&root, "cart.py", "Cart.looseonly");
    assert_eq!(report["callSites"].as_array().unwrap().len(), 0);
    assert_eq!(report["partial"], true);
    let gaps = report["incompleteFiles"].as_array().unwrap();
    assert_eq!(gaps.len(), 1);
    assert_eq!(gaps[0]["file"], "loose.py");
    assert_eq!(gaps[0]["line"], 11);
}

#[test]
fn python_unqualified_receiver_lines_keep_earlier_export_reference() {
    let root = RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/symbols/python-unqualified-lines",
    );
    let report = call_val(&root, "cart.py", "total");
    let rows: Vec<_> = report["callSites"]
        .as_array()
        .expect("callSites")
        .iter()
        .map(|row| (row["file"].as_str().unwrap(), row["line"].as_u64().unwrap()))
        .collect();
    assert_eq!(rows, vec![("use.py", 1)], "{report}");
}
