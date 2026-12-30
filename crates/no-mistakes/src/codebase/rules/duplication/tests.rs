use super::*;
use no_mistakes_metrics::duplication::DuplicationSource;

#[test]
fn duplication_languages_cover_display_names_and_errors() {
    use DuplicationLanguage::*;
    for (lang, expected) in [
        (JsTs, "TS/JS"),
        (Python, "Python"),
        (Rust, "Rust"),
        (Go, "Go"),
        (Java, "Java"),
        (Kotlin, "Kotlin"),
        (CSharp, "C#"),
        (Swift, "Swift"),
        (Dart, "Dart"),
        (Ruby, "Ruby"),
        (Php, "PHP"),
        (Elixir, "Elixir"),
        (Bash, "Bash"),
    ] {
        assert_eq!(lang.display_name(), expected);
        assert_eq!(
            lang.tree_sitter_language().is_some(),
            !matches!(lang, JsTs | Python)
        );
    }
    assert!(collect_tree_sitter_tokens(JsTs, "").is_err());
    assert!(collect_tree_sitter_tokens(Rust, "").unwrap().is_empty());
    assert!(collect_tree_sitter_tokens(Rust, "pub fn broken( { let x = ; }").is_err());

    let go_a =
        collect_tree_sitter_tokens(Go, "package p\nfunc f(x int) T { return T{ID: x} }").unwrap();
    let go_b =
        collect_tree_sitter_tokens(Go, "package p\nfunc g(y int) T { return T{Code: y} }").unwrap();
    assert!(no_mistakes_metrics::duplication::detect(
        &[
            DuplicationSource {
                file: "a.go",
                tokens: &go_a,
                suppressed: &[]
            },
            DuplicationSource {
                file: "b.go",
                tokens: &go_b,
                suppressed: &[]
            },
        ],
        go_a.len() - 1,
        0,
    )
    .is_empty());

    let kt_a =
        collect_tree_sitter_tokens(Kotlin, "fun f(limit: Int) { for (i in 0..limit) {} }").unwrap();
    let kt_b =
        collect_tree_sitter_tokens(Kotlin, "fun g(count: Int) { for (j in 0..count) {} }").unwrap();
    assert!(!no_mistakes_metrics::duplication::detect(
        &[
            DuplicationSource {
                file: "a.kt",
                tokens: &kt_a,
                suppressed: &[]
            },
            DuplicationSource {
                file: "b.kt",
                tokens: &kt_b,
                suppressed: &[]
            },
        ],
        kt_a.len(),
        0,
    )
    .is_empty());
}

#[test]
fn rust_tree_sitter_fixes_field_and_path_names() {
    let tokens = |source| collect_tree_sitter_tokens(DuplicationLanguage::Rust, source).unwrap();
    let renamed = tokens(
        "fn f(value: i32) -> bool { let row = Item { id: value, amount: value }; row.id == 0 || row.amount < 0 }",
    );
    let renamed_clone = tokens(
        "fn g(other: i32) -> bool { let item = Item { id: other, amount: other }; item.id == 0 || item.amount < 0 }",
    );
    let other_fields = tokens(
        "fn g(other: i32) -> bool { let item = Item { code: other, total: other }; item.code == 0 || item.total < 0 }",
    );
    use no_mistakes_metrics::duplication::SourceToken;
    fn sources<'a>(
        left: &'a [SourceToken],
        right: &'a [SourceToken],
    ) -> [DuplicationSource<'a>; 2] {
        [
            DuplicationSource {
                file: "a.rs",
                tokens: left,
                suppressed: &[],
            },
            DuplicationSource {
                file: "b.rs",
                tokens: right,
                suppressed: &[],
            },
        ]
    }
    assert!(
        !no_mistakes_metrics::duplication::detect(
            &sources(&renamed, &renamed_clone),
            renamed.len(),
            0
        )
        .is_empty(),
        "renamed locals with the same field names should match"
    );
    assert!(
        no_mistakes_metrics::duplication::detect(
            &sources(&renamed, &other_fields),
            renamed.len(),
            0
        )
        .is_empty(),
        "struct field names stay fixed"
    );
    let io_path = tokens(
        "fn load(value: i32) -> bool { let row = std::io::Error; let item = Item { id: value }; item.id == 0 }",
    );
    let fmt_path = tokens(
        "fn load(value: i32) -> bool { let row = std::fmt::Error; let item = Item { id: value }; item.id == 0 }",
    );
    assert!(
        no_mistakes_metrics::duplication::detect(&sources(&io_path, &fmt_path), io_path.len(), 0)
            .is_empty(),
        "path segments after :: stay fixed"
    );
}

#[test]
fn rust_tree_sitter_preserves_literal_keys_and_macro_separators() {
    for (left, right) in [
        (
            r##"fn a() { consume(r#"abc"#); }"##,
            r##"fn a() { consume(br#"abc"#); }"##,
        ),
        (r#"fn a() { consume(r""); }"#, "fn a() { consume(); }"),
        (
            "fn a() { Entry { id, ..rest }; }",
            "fn a() { Entry { name, ..rest }; }",
        ),
        ("fn a() { Self::new(); }", "fn a() { Other::new(); }"),
        ("fn a(x: &'static str) {}", "fn a(x: &'inner str) {}"),
        (
            "macro_rules! m { ($($x:expr),*) => {} }",
            "macro_rules! m { ($($x:expr);*) => {} }",
        ),
        (
            "macro_rules! m { ($($x:expr)*) => { $($x),* } }",
            "macro_rules! m { ($($x:expr)*) => { $($x);* } }",
        ),
    ] {
        assert!(!rust_matches(left, right), "{left} and {right}");
    }
}

#[test]
fn rust_tree_sitter_allows_consistent_renames() {
    for (left, right) in [
        (
            "fn a() -> Foo { Foo::new() }",
            "fn b() -> Bar { Bar::new() }",
        ),
        (
            "fn a() { 'first: loop { break 'first; } }",
            "fn b() { 'second: loop { break 'second; } }",
        ),
        (
            "macro_rules! a { ($($x:expr),*) => { $($x),* } }",
            "macro_rules! b { ($($y:expr),*) => { $($y),* } }",
        ),
    ] {
        assert!(rust_matches(left, right), "{left} and {right}");
    }
}

fn rust_matches(left: &str, right: &str) -> bool {
    let [a, b] =
        [left, right].map(|s| collect_tree_sitter_tokens(DuplicationLanguage::Rust, s).unwrap());
    let files = [
        DuplicationSource {
            file: "a.rs",
            tokens: &a,
            suppressed: &[],
        },
        DuplicationSource {
            file: "b.rs",
            tokens: &b,
            suppressed: &[],
        },
    ];
    !no_mistakes_metrics::duplication::detect(&files, a.len().max(b.len()), 0).is_empty()
}

fn saved_rust_matches(left: &str, right: &str) -> bool {
    let read = |name: &str| {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/metrics/duplication")
            .join(name);
        std::fs::read_to_string(path).unwrap()
    };
    let (left, right) = (read(left), read(right));
    let a = collect_tree_sitter_tokens(DuplicationLanguage::Rust, &left).unwrap();
    let b = collect_tree_sitter_tokens(DuplicationLanguage::Rust, &right).unwrap();
    let files = [
        DuplicationSource {
            file: "a.rs",
            tokens: &a,
            suppressed: &[],
        },
        DuplicationSource {
            file: "b.rs",
            tokens: &b,
            suppressed: &[],
        },
    ];
    !no_mistakes_metrics::duplication::detect(&files, 35, 0).is_empty()
}

#[test]
fn saved_rust_fixtures_ignore_docs_and_keep_path_segments_fixed() {
    assert!(saved_rust_matches("rust-path-a.rs", "rust-path-b.rs"));
    assert!(!saved_rust_matches(
        "rust-path-a.rs",
        "rust-path-different.rs"
    ));
    let source = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/metrics/duplication/rust-struct.rs"),
    )
    .unwrap();
    assert!(
        !collect_tree_sitter_tokens(DuplicationLanguage::Rust, &source)
            .unwrap()
            .is_empty()
    );
    let spaced = collect_tree_sitter_tokens(
        DuplicationLanguage::Rust,
        "fn a(x: &u32) -> &u32 { let v = &x; v }",
    )
    .unwrap();
    let compact = collect_tree_sitter_tokens(
        DuplicationLanguage::Rust,
        "fn a(x: &u32) -> &u32 { let v=&x; v }",
    )
    .unwrap();
    assert_eq!(spaced.len(), compact.len());
}

#[test]
fn rust_tree_sitter_keeps_the_defining_crate_distinct_from_named_roots() {
    let crate_root = "macro_rules! m { ($a:expr) => { $crate::helper($a) } }";
    let named = "macro_rules! m { ($a:expr) => { named::helper($a) } }";
    let renamed = "macro_rules! m { ($b:expr) => { $crate::helper($b) } }";
    assert!(!rust_matches(crate_root, named));
    assert!(rust_matches(crate_root, renamed));
}

#[test]
fn generated_markers_are_limited_to_standard_headers() {
    let cases: Vec<(String, String, bool)> = serde_json::from_str(include_str!(
        "../../../../../../fixtures/metrics/duplication/generated-headers.json"
    ))
    .unwrap();
    for (extension, source, expected) in cases {
        let path = PathBuf::from("input").with_extension(extension);
        let language = DuplicationLanguage::from_path(&path).unwrap();
        assert_eq!(
            generated::generated(language, &source),
            expected,
            "{source}"
        );
    }
}
