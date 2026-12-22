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
        .map(|s| (source[s.start as usize..s.end as usize].to_owned(), s.tight))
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
        (
            "if else",
            "fn f() { if x { a() } else { b() } }",
            "{ a() } ",
        ),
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
        let (text, tight) = &found[0];
        assert_eq!(text.trim_end(), first.trim_end(), "{name}");
        assert!(tight, "{name}");
    }
    assert_eq!(
        sibling_text("fn f() { match m { A => a(), B => b(), C => c() } }").len(),
        2
    );
}

#[test]
fn a_tight_sibling_ends_at_its_separator() {
    // The comma, or `else`, is kept so a reason before it still belongs here.
    let found = sibling_text("fn f() { g(a() /* r */, b()); }");
    assert_eq!(found, [("a() /* r */".to_owned(), true)]);
    let found = sibling_text("fn f() { if x { a() } /* r */ else { b() } }");
    assert_eq!(found, [("{ a() } /* r */ ".to_owned(), true)]);
}

#[test]
fn a_sibling_followed_on_a_later_line_ends_at_its_expression() {
    let found = sibling_text("fn f() {\n    g(\n        a(),\n        b(),\n    );\n}");
    assert_eq!(found, [("a()".to_owned(), false)]);
}

#[test]
fn single_expressions_have_no_siblings() {
    assert!(sibling_text("fn f() { g(a()); (a(),); [a()]; if x { a() } join!(a()); }").is_empty());
}

#[test]
fn macro_inputs_are_siblings_split_as_the_sql_collector_splits_them() {
    let cases = [
        ("join", "fn f() { join!(a(), b()); }", "a()"),
        (
            "try_join",
            "fn f() { tokio::try_join!(a() /* r */, b())?; }",
            "a() /* r */",
        ),
        ("vec", "fn f() { vec![a(), b()]; }", "a()"),
        (
            "select",
            "fn f() { select! { _ = a() => 1, _ = b() => 2 } }",
            "_ = a() => 1",
        ),
        (
            "select else",
            "fn f() { select! { _ = a() => 1, else => 2 } }",
            "_ = a() => 1",
        ),
    ];
    for (name, source, first) in cases {
        let found = sibling_text(source);
        assert_eq!(found.len(), 1, "{name}");
        assert_eq!(found[0].0, first, "{name}");
        assert!(found[0].1, "{name}");
    }
}

#[test]
fn macro_bodies_that_are_not_lists_have_no_siblings() {
    assert!(sibling_text("fn f() { dsl!(a() => b()); println!(); }").is_empty());
}
