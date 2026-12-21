use super::{call_sites, siblings};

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

#[test]
fn raw_identifiers_match_their_plain_names() {
    let found =
        sites("fn run(db: Db) { r#lock_row(db); ledger::r#lock_row(db); db.r#lock_row(); }");
    let names: Vec<_> = found.into_iter().map(|site| site.0).collect();
    assert_eq!(names, ["lock_row", "ledger.lock_row", "lock_row"]);
}

fn sibling_text(source: &str) -> Vec<(String, bool)> {
    siblings(&syn::parse_file(source).unwrap())
        .into_iter()
        .map(|(start, end, tight)| (source[start as usize..end as usize].to_owned(), tight))
        .collect()
}

#[test]
fn every_group_of_expressions_contributes_all_but_its_last() {
    let cases = [
        (
            "match",
            "fn f() { match m { A => a(), B => b(), C => c() } }",
            "A => a()",
        ),
        ("if else", "fn f() { if x { a() } else { b() } }", "{ a() }"),
        ("tuple", "fn f() { (a(), b()); }", "a()"),
        ("array", "fn f() { [a(), b()]; }", "a()"),
        ("call arguments", "fn f() { g(a(), b()); }", "a()"),
        ("method arguments", "fn f() { x.g(a(), b()); }", "a()"),
        (
            "closure arguments",
            "fn f() { g(|| a(), || b()); }",
            "|| a()",
        ),
        (
            "struct fields",
            "fn f() { S { x: a(), y: b() }; }",
            "x: a()",
        ),
    ];
    for (name, source, first) in cases {
        let found = sibling_text(source);
        assert_eq!(found[0], (first.to_owned(), true), "{name}");
    }
    assert_eq!(
        sibling_text("fn f() { match m { A => a(), B => b(), C => c() } }").len(),
        2
    );
}

#[test]
fn a_sibling_followed_on_a_later_line_is_not_tight() {
    let found = sibling_text("fn f() {\n    g(\n        a(),\n        b(),\n    );\n}");
    assert_eq!(found, [("a()".to_owned(), false)]);
}

#[test]
fn single_expressions_and_macro_arguments_have_no_siblings() {
    assert!(sibling_text("fn f() { g(a()); (a(),); [a()]; if x { a() } }").is_empty());
    assert!(sibling_text("fn f() { join!(a(), b()); vec![a(), b()]; }").is_empty());
}
