use super::collect_literal_fragment_refs;

#[test]
fn accepts_pure_literal_expressions_and_comments() {
    let cases = [
        r#"[
            // Literal tuple rows
            ("joined_view", "joined-view.yml"),
            ("text_view", "text-view.yml"),
        ]"#,
        r#"[("neg", -1), ("float", -2.5), ("flag", true), ("ch", 'x')]"#,
        r#"&[b"bytes", c"cstr", (b'a', ("nested", 0))]"#,
        r#"[0; 4]"#,
        r#"(("a", "b"))"#,
    ];
    for source in cases {
        assert!(
            collect_literal_fragment_refs(source).is_some(),
            "expected literal fragment to be accepted: {source}"
        );
    }
}

#[test]
fn extracts_repo_fixture_literals_from_string_elements() {
    let refs = collect_literal_fragment_refs(
        r#"[("fixtures/sample/data.yml", "fixtures/sample/data.yml")]"#,
    )
    .expect("literal array should be accepted");
    assert_eq!(refs, vec!["repo:fixtures/sample/data.yml"]);
}

#[test]
fn rejects_attributes_macros_calls_expressions_and_malformed_input() {
    let rejected = [
        "",
        "   // only a comment\n",
        r#"#[allow(dead_code)] [("a", "b")]"#,
        "/// doc comment\n[(\"a\", \"b\")]",
        r#"[("a", include_str!("data.txt"))]"#,
        r#"vec!["a", "b"]"#,
        r#"[("a", std::fs::read_to_string("x").unwrap())]"#,
        r#"[("a", helper())]"#,
        r#"[("a", VALUE)]"#,
        r#"[Item { name: "a" }]"#,
        r#"{ ("a", "b") }"#,
        r#"[1 + 2]"#,
        r#"&mut [1, 2]"#,
        r#"[("a", "b")] ; extra"#,
        r#"[("a", "b""#,
        r#"const ROWS: &[&str] = &["a"];"#,
        r#"if true { 1 } else { 2 }"#,
        r#"!true"#,
        r#"[0; COUNT]"#,
    ];
    for source in rejected {
        assert!(
            collect_literal_fragment_refs(source).is_none(),
            "expected non-literal fragment to be rejected: {source}"
        );
    }
}
