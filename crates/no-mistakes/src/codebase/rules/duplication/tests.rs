use super::*;
use crate::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_and_sources, CheckFactPlan,
};
use std::sync::Arc;

#[test]
fn duplication_and_complexity_share_scoped_parser_tokens() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/duplication/fixture/project")
        .canonicalize()
        .unwrap();
    let files = ["src/send.ts", "src/refund.ts"].map(|file| root.join(file));
    let config = crate::config::v2::load_v2_config(&root, None).unwrap();
    let paths = super::super::complexity::required_files(&root, &config, &files, None).unwrap();
    let facts = collect_check_facts_with_graph_files_playwright_and_sources(
        &root,
        files.to_vec(),
        Vec::new(),
        CheckFactPlan {
            imports: true,
            complexity_paths: paths,
            ..Default::default()
        },
        None,
        super::super::source_store_for_files(&files),
    );
    assert_eq!(facts.stats.files_parsed, files.len());
    for file in files {
        let facts = &facts.ts[&file];
        assert!(facts
            .complexity
            .standard
            .as_ref()
            .is_some_and(|values| !values.is_empty()));
        assert!(facts
            .complexity
            .duplication
            .as_ref()
            .is_some_and(|tokens| !tokens.is_empty()));
    }
}

#[test]
fn standalone_duplication_applies_the_saved_baseline() {
    let root = fixture_root();
    let files = ["src/send.ts", "src/refund.ts"].map(|file| root.join(file));
    let config =
        crate::config::v2::load_v2_config(&root, Some(&root.join("baseline.yml"))).unwrap();
    assert!(check_with_files(&root, &config, &files).unwrap().is_empty());
    let without_baseline = crate::config::v2::load_v2_config(&root, None).unwrap();
    let findings = check_with_files(&root, &without_baseline, &files).unwrap();
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].file, "src/refund.ts");
}

#[test]
fn missing_prepared_tokens_report_unsuppressed_sources() {
    let root = fixture_root();
    let files = ["src/send.ts", "prepared/suppressed.ts"].map(|file| root.join(file));
    let config =
        crate::config::v2::load_v2_config(&root, Some(&root.join("missing-prepared.yml"))).unwrap();
    let sources = super::super::source_store_for_files(&files);
    let rule = config
        .rule_applications(RULE_ID)
        .into_iter()
        .next()
        .unwrap();
    let result = evaluate_application(
        &root,
        &config,
        &files,
        &Pass::new(None),
        &sources,
        None,
        rule,
    )
    .unwrap();
    assert_eq!(result.findings.len(), 1, "{:?}", result.findings);
    assert_eq!(result.findings[0].file, "src/send.ts");
    assert!(result.findings[0]
        .message
        .contains("prepared tokens are unavailable"));
}

fn fixture_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/duplication/fixture/project")
        .canonicalize()
        .unwrap()
}

#[test]
fn missing_duplication_baseline_names_the_file() {
    let root = fixture_root();
    let files = [root.join("src/send.ts")];
    let config =
        crate::config::v2::load_v2_config(&root, Some(&root.join("missing-baseline.yml"))).unwrap();
    let error = check_with_files(&root, &config, &files).unwrap_err();
    assert!(format!("{error:#}").contains("missing-baseline.json"));
}

#[test]
fn duplication_reports_errors_from_direct_rule_applications() {
    let root = fixture_root();
    let files = [root.join("src/send.ts")];
    let raw = std::fs::read_to_string(root.join("invalid-applications.yml")).unwrap();
    let config: NoMistakesConfig = serde_yaml::from_str(&raw).unwrap();
    let sources = super::super::source_store_for_files(&files);
    let expected = [
        "glob",
        "minTokens",
        "minTokens",
        "duplication threshold paths",
        "duplicate",
    ];
    let rules = config.rule_applications(RULE_ID);
    assert_eq!(rules.len(), expected.len());
    for (rule, detail) in rules.into_iter().zip(expected) {
        let error = evaluate_application(
            &root,
            &config,
            &files,
            &Pass::new(None),
            &sources,
            None,
            rule,
        )
        .err()
        .expect("invalid application should fail");
        assert!(format!("{error:#}").contains(detail), "{error:#}");
    }
    assert!(add_demands(&root, &config, &files, &mut BTreeMap::new()).is_err());
}

#[test]
fn standalone_duplication_retains_suppression_provenance() {
    let root = fixture_root().with_file_name("suppression");
    let files = ["src/a-visible.ts", "src/z-suppressed.ts"].map(|file| root.join(file));
    let config = crate::config::v2::load_v2_config(&root, None).unwrap();
    let result = super::super::quality_metrics::diagnostics_with_files(
        &root,
        &config,
        &files,
        diagnostics_prepared,
    )
    .unwrap();
    assert!(result.findings.is_empty(), "{:?}", result.findings);
    assert_eq!(result.suppressed.len(), 1, "{:?}", result.suppressed);
    assert_eq!(result.suppressed[0].source_file, "src/z-suppressed.ts");
}

#[test]
fn duplication_shares_rust_tokens_across_applications_until_the_pass_ends() {
    let root = fixture_root().with_file_name("languages").join("rust");
    let files = ["src/original.rs", "src/clone.rs"].map(|file| root.join(file));
    let sources = super::super::source_store_for_files(&files);
    let pass = Pass::new(None);
    let source = sources.read_source_path(&files[0]).unwrap();
    let first = pass
        .tokens(&sources, &files[0], DuplicationLanguage::Rust, &source)
        .unwrap();
    let second = pass
        .tokens(&sources, &files[0], DuplicationLanguage::Rust, &source)
        .unwrap();
    assert!(Arc::ptr_eq(&first, &second));
    let retained = Arc::downgrade(&first);
    drop((first, second));
    assert_eq!(sources.physical_read_count(), 1);

    let config = crate::config::v2::load_v2_config(&root, None).unwrap();
    let rule = config
        .rule_applications(RULE_ID)
        .into_iter()
        .next()
        .unwrap();
    let run_one =
        evaluate_application(&root, &config, &files, &pass, &sources, None, rule).unwrap();
    let run_two =
        evaluate_application(&root, &config, &files, &pass, &sources, None, rule).unwrap();
    assert_eq!(run_one.findings.len(), 1);
    assert_eq!(run_one.findings, run_two.findings);
    assert!(retained.upgrade().is_some());
    drop(pass);
    assert!(retained.upgrade().is_none());
    assert_eq!(sources.physical_read_count(), 2);
}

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
        go_a.len(),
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
