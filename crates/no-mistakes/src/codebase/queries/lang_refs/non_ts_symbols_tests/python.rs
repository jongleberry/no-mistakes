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
            ("prime.py", 6),
            ("reexported.py", 6),
            ("shop.py", 6),
        ],
        "{report}"
    );
    assert!(sites.iter().all(|row| row["referenceOnly"] == true));
    assert_eq!(report["partial"], true);
    let gaps = report["incompleteFiles"].as_array().unwrap();
    assert_eq!(gaps.len(), 2);
    assert_eq!(gaps[0]["file"], "loose.py");
    assert_eq!(gaps[0]["reason"], "unproven-python-receiver");
    assert_eq!(gaps[0]["line"], 2);
    assert_eq!(gaps[1]["file"], "returned.py");
    assert_eq!(gaps[1]["reason"], "unproven-python-receiver");
    assert_eq!(gaps[1]["line"], 10);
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
