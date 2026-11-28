use super::{ctx, project_ext, Sink};
use crate::codebase::rules::query_reached_per_item::languages::resolve::project;
use crate::config::v2::Unanalyzable;
use std::path::Path;

#[test]
fn dotted_export_selectors_match_qualified_calls_and_keep_boundaries() {
    let sinks = vec![Sink {
        kind: "store".to_string(),
        module: "example.store".to_string(),
        export: "client.query".to_string(),
    }];
    let context = ctx(&sinks, Unanalyzable::Advise);

    let cases = [
        (
            "py",
            "def load(items):\n    for item in items:\n        example.store.client.query(item)\n        example.store.client.write_row(item)\n        example.store_extra.client.query(item)\n",
        ),
        (
            "rs",
            "fn load(items: &[&str]) {\n    for item in items {\n        example::store::client::query(item);\n        example::store::client::write_row(item);\n        example::store_extra::client::query(item);\n    }\n}\n",
        ),
        (
            "go",
            "func load(items []string) {\n    for _, item := range items {\n        example.store.client.query(item)\n        example.store.client.write_row(item)\n        example.store_extra.client.query(item)\n    }\n}\n",
        ),
    ];

    for (ext, source) in cases {
        let findings = project("worker", Some(source), ext, &context);
        assert_eq!(findings.len(), 2, "{ext}: {findings:#?}");
        assert!(
            findings.iter().any(|finding| {
                finding.causes.is_empty() && finding.message.contains("load → client.query")
            }),
            "{ext}: {findings:#?}"
        );
        assert!(
            findings.iter().any(|finding| {
                finding
                    .causes
                    .first()
                    .is_some_and(|cause| cause.kind == "unresolved-dispatch")
                    && finding.message.contains("store_extra")
            }),
            "{ext}: {findings:#?}"
        );
    }
}

#[test]
fn python_ast_parser_handles_fstrings_comprehensions_annotations_and_unparseable_files() {
    let fstring = project_ext(
        "def load(items):\n    for item in items:\n        msg = f\"{example.store.read_row(item)}\"\n",
        "py",
    );
    assert_eq!(fstring.len(), 1, "{fstring:#?}");
    assert!(fstring[0].message.contains("load → read_row"));

    let while_in = project_ext(
        "def load(items):\n    while item in example.store.read_row(items):\n        pass\n",
        "py",
    );
    assert_eq!(while_in.len(), 1, "{while_in:#?}");
    assert!(while_in[0].message.contains("while `example.store.read_row`"));

    let dict_iter = project_ext(
        "def load(items):\n    for item in {\"k\": example.store.read_row(items)}:\n        pass\n",
        "py",
    );
    assert!(dict_iter.is_empty(), "{dict_iter:#?}");

    let annotation = project_ext(
        "def fetch(item) -> example.store.read_row(int):\n    return item\ndef load(items):\n    for item in items:\n        fetch(item)\n",
        "py",
    );
    assert!(annotation.is_empty(), "{annotation:#?}");

    let comp = project_ext(
        "def load(items):\n    return [example.store.read_row(x) for x in items]\n",
        "py",
    );
    assert_eq!(comp.len(), 1, "{comp:#?}");
    assert!(comp[0].message.contains("load → read_row"));

    let dict_comp = project_ext(
        "def load(items):\n    a = {x: example.store.read_row(x) for x in items if ok(x)}\n    b = {example.store.read_row(y) for x in items for y in x if ready(y)}\n    c = (example.store.read_row(x) for x in items)\n    return (a, b, c)\n",
        "py",
    );
    assert_eq!(dict_comp.len(), 5, "{dict_comp:#?}");

    let decorated = project_ext(
        "@wrap\ndef load(items, fallback=default_value()):\n    def inner():\n        for item in items:\n            example.store.read_row(item)\n    return inner\n",
        "py",
    );
    assert_eq!(decorated.len(), 1, "{decorated:#?}");

    let lambda_boundary = project_ext(
        "def load(items):\n    for item in items:\n        cb = lambda x=1: example.store.read_row(x)\n",
        "py",
    );
    assert!(lambda_boundary.is_empty(), "{lambda_boundary:#?}");

    let dynamic_attr = project_ext(
        "def load(items):\n    for item in items:\n        get_client().read_row(item)\n        get_fn()(item)\n",
        "py",
    );
    assert!(
        dynamic_attr
            .iter()
            .any(|finding| finding.import.as_deref() == Some("<expr>.read_row")),
        "{dynamic_attr:#?}"
    );

    let unparseable = project_ext(")))\n", "py");
    assert_eq!(unparseable.len(), 1, "{unparseable:#?}");
    assert_eq!(unparseable[0].causes[0].kind, "unresolved-dispatch");
}

#[test]
fn rust_syn_parser_handles_visibility_raw_idents_loops_methods_and_unparseable_files() {
    let rust = project_ext(
        "pub(crate) fn fetch(r#type: &str) {\n    example::store::read_row(r#type);\n}\nstruct Worker;\nimpl Worker {\n    pub(crate) fn run(&self, items: &[&str]) {\n        for item in items {\n            fetch(item);\n        }\n        items.iter().for_each(|item| {\n            example::store::read_row(item);\n        });\n        loop {\n            get_client().read_row(1);\n            break;\n        }\n        for item in items {\n            let _deferred = || example::store::read_row(item);\n        }\n    }\n}\n",
        "rs",
    );
    assert!(
        rust.iter()
            .any(|finding| finding.message.contains("run → fetch → read_row")),
        "{rust:#?}"
    );
    assert!(
        rust.iter()
            .any(|finding| finding.message.contains("each `example::store::read_row`")),
        "{rust:#?}"
    );
    assert!(
        rust.iter()
            .any(|finding| finding.import.as_deref() == Some("<expr>.read_row")),
        "{rust:#?}"
    );
    assert_eq!(
        rust.iter()
            .filter(|finding| finding.causes.is_empty())
            .count(),
        2,
        "{rust:#?}"
    );

    let pat_shadow = project_ext(
        "fn fetch(item: &str) {\n    example::store::read_row(item);\n}\ntrait Runner {\n    fn run_trait(&self, items: &[&str]) {\n        for item in items {\n            (get_fn())(item);\n            fetch(item);\n        }\n    }\n}\nfn load((items, fetch): (&[&str], fn(&str))) {\n    for item in items {\n        fetch(item);\n    }\n}\n",
        "rs",
    );
    assert!(
        pat_shadow
            .iter()
            .any(|finding| finding.message.contains("run_trait → fetch → read_row")),
        "{pat_shadow:#?}"
    );
    assert!(
        pat_shadow.iter().any(|finding| {
            finding.causes.first().is_some_and(|c| c.kind == "unresolved-dispatch")
                && finding.message.contains("`fetch`")
        }),
        "{pat_shadow:#?}"
    );

    let unparseable = project_ext("fn broken( { let eof = '", "rs");
    assert_eq!(unparseable.len(), 1, "{unparseable:#?}");
    assert_eq!(unparseable[0].causes[0].kind, "unresolved-dispatch");
}

#[test]
fn saved_fixtures_lock_dotted_exports_and_record_ruby_elixir_paren_free_gap() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dotted_root = manifest_dir
        .join("../../test-cases/rules/query-reached-per-item/language-call-policy-dotted-export");
    let dotted_sinks = vec![Sink {
        kind: "store".to_string(),
        module: "example.store".to_string(),
        export: "client.query".to_string(),
    }];
    let dotted_ctx = ctx(&dotted_sinks, Unanalyzable::Advise);
    for (rel, ext) in [
        ("python/worker.py", "py"),
        ("rust/worker.rs", "rs"),
        ("go/worker.go", "go"),
    ] {
        let source = std::fs::read_to_string(dotted_root.join(rel)).unwrap();
        let findings = project(rel, Some(&source), ext, &dotted_ctx);
        assert_eq!(findings.len(), 1, "{rel}: {findings:#?}");
        assert!(findings[0].causes.is_empty(), "{rel}: {findings:#?}");
        assert!(
            findings[0].message.contains("load → client.query"),
            "{rel}: {findings:#?}"
        );
    }

    let gap_root = manifest_dir
        .join("../../test-cases/rules/query-reached-per-item/language-call-policy-paren-free-gap");
    for (rel, ext) in [("ruby/worker.rb", "rb"), ("elixir/worker.ex", "ex")] {
        let source = std::fs::read_to_string(gap_root.join(rel)).unwrap();
        let findings = project_ext(&source, ext);
        assert!(
            findings.is_empty(),
            "{rel} gap changed (remove gap expectation once tree-sitter lands): {findings:#?}"
        );
    }
}
