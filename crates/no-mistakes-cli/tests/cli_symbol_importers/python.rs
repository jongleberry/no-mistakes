use super::query_in;

#[test]
fn python_pack_has_a_resolved_caller() {
    let report = query_in("python-pack", &["dead-exports", "helpers/picking.py"]);
    assert_eq!(report["partial"], false);
    assert_eq!(report["anyDead"], false);
    assert_eq!(report["results"][0]["importerCount"], 1);
    let users = query_in("python-pack", &["dependents", "helpers/picking.py#pack"]);
    assert_eq!(users["files"][0]["path"], "api/uses.py");
}

#[test]
fn python_pack_with_conditional_module_is_uncertain() {
    let report = query_in("python-uncertain", &["dead-exports", "helpers/picking.py"]);
    assert_eq!(report["partial"], true);
    assert_eq!(report["anyDead"], false);
    assert_eq!(report["results"][0]["uncertain"], true);
}
