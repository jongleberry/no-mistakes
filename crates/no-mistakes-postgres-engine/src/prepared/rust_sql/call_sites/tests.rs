use super::call_sites;

fn sites(source: &str) -> Vec<(String, u32, u32)> {
    call_sites(&syn::parse_file(source).unwrap())
        .into_iter()
        .map(|site| (site.callee, site.line, site.arg_count))
        .collect()
}

#[test]
fn records_path_and_method_calls_in_source_order() {
    let found = sites(
        "async fn run(db: Db) {\n    lock_row(db, 1).await;\n    ledger::lock_row(db).await;\n    db.lock_row().await;\n}\n",
    );
    assert_eq!(
        found,
        [
            ("lock_row".to_owned(), 2, 2),
            ("ledger.lock_row".to_owned(), 3, 1),
            ("lock_row".to_owned(), 4, 0),
        ]
    );
}

#[test]
fn ignores_calls_through_non_path_callees() {
    assert_eq!(sites("fn run() { (get())(); }").len(), 1);
}
