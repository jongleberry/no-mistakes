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
    assert!(while_in[0]
        .message
        .contains("while `example.store.read_row`"));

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
        "def fetch(item):\n    return lambda: example.store.read_row(item)\ndef load(items):\n    for item in items:\n        fetch(item)\n        cb = lambda x=1: example.store.read_row(x)\n",
        "py",
    );
    assert!(lambda_boundary.is_empty(), "{lambda_boundary:#?}");

    let generator_boundary = project_ext(
        "def deferred_gen(item):\n    return (example.store.read_row(item) for _ in (0,))\ndef eager_iter(item):\n    return (x for x in example.store.read_row(item))\ndef load(items):\n    for item in items:\n        deferred_gen(item)\n        eager_iter(item)\n",
        "py",
    );
    assert!(
        generator_boundary
            .iter()
            .any(|finding| finding.message.contains("load → eager_iter → read_row")),
        "{generator_boundary:#?}"
    );
    assert!(
        !generator_boundary
            .iter()
            .any(|finding| finding.message.contains("deferred_gen")),
        "{generator_boundary:#?}"
    );
    assert!(
        generator_boundary
            .iter()
            .any(|finding| finding.message.contains("<module> → read_row")),
        "{generator_boundary:#?}"
    );

    let module_and_nested = project_ext(
        "def fetch(item):\n    example.store.read_row(item)\nfor item in items:\n    example.store.read_row(item)\ndef outer(fetch):\n    def inner(items):\n        for item in items:\n            fetch(item)\n",
        "py",
    );
    assert!(
        module_and_nested
            .iter()
            .any(|finding| finding.message.contains("<module> → read_row")),
        "{module_and_nested:#?}"
    );
    assert!(
        module_and_nested.iter().any(|finding| {
            finding
                .causes
                .first()
                .is_some_and(|c| c.kind == "unresolved-dispatch")
                && finding.message.contains("`fetch`")
        }),
        "{module_and_nested:#?}"
    );

    let dynamic_attr = project_ext(
        "def load(items):\n    for item in items:\n        get_client().read_row(item)\n        handlers[0](item)\n",
        "py",
    );
    assert!(
        dynamic_attr
            .iter()
            .any(|finding| finding.import.as_deref() == Some("<expr>.read_row")),
        "{dynamic_attr:#?}"
    );
    assert!(
        dynamic_attr
            .iter()
            .any(|finding| finding.import.as_deref() == Some("<expr>")),
        "{dynamic_attr:#?}"
    );

    let unparseable = project_ext(")))\n", "py");
    assert_eq!(unparseable.len(), 1, "{unparseable:#?}");
    assert_eq!(unparseable[0].causes[0].kind, "unresolved-dispatch");
}

#[test]
fn rust_syn_parser_handles_visibility_raw_idents_loops_methods_and_unparseable_files() {
    let rust = project_ext(
        "pub(crate) fn fetch(r#type: &str) {\n    example::store::read_row(r#type);\n}\nfn deferred_helper(item: &str) {\n    let _cb = || example::store::read_row(item);\n}\nstruct Worker;\nimpl Worker {\n    pub(crate) fn run(&self, items: &[&str]) {\n        for item in items {\n            fetch(item);\n            deferred_helper(item);\n        }\n        items.iter().for_each(|item| {\n            example::store::read_row(item);\n        });\n        loop {\n            get_client().read_row(1);\n            handlers[0](1);\n            tuple.0.read_row(1);\n            break;\n        }\n        for item in items {\n            let _deferred = || example::store::read_row(item);\n            items.iter().for_each(fetch);\n        }\n    }\n}\n",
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
    assert!(
        rust.iter()
            .any(|finding| finding.import.as_deref() == Some("<expr>")),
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
        "fn fetch(item: &str) {\n    example::store::read_row(item);\n}\ntrait Runner {\n    fn decl(&self);\n    fn run_trait(&self, items: &[&str]) {\n        for item in items {\n            (get_fn())(item);\n            fetch(item);\n        }\n    }\n}\nfn outer(fetch: fn(&str)) {\n    fn inner(items: &[&str]) {\n        for item in items {\n            fetch(item);\n        }\n    }\n}\nfn load((items, fetch): (&[&str], fn(&str))) {\n    for item in items {\n        fetch(item);\n    }\n}\n",
        "rs",
    );
    assert!(
        pat_shadow
            .iter()
            .any(|finding| finding.message.contains("run_trait → fetch → read_row")),
        "{pat_shadow:#?}"
    );
    assert!(
        pat_shadow
            .iter()
            .any(|finding| finding.import.as_deref() == Some("<expr>")),
        "{pat_shadow:#?}"
    );
    assert_eq!(
        pat_shadow
            .iter()
            .filter(|finding| {
                finding
                    .causes
                    .first()
                    .is_some_and(|c| c.kind == "unresolved-dispatch")
                    && finding.message.contains("`fetch`")
            })
            .count(),
        2,
        "{pat_shadow:#?}"
    );

    let unparseable = project_ext("fn broken( { let eof = '", "rs");
    assert_eq!(unparseable.len(), 1, "{unparseable:#?}");
    assert_eq!(unparseable[0].causes[0].kind, "unresolved-dispatch");

    let async_and_closure = project_ext(
        "fn fetch(item: &str) {\n    example::store::read_row(item);\n}\nfn unpolled(item: &str) {\n    let _f = async { example::store::read_row(item); };\n}\nasync fn run_async(items: &[&str]) {\n    for item in items {\n        let _f = async { example::store::read_row(item); };\n        unpolled(item);\n        async { example::store::read_row(item); }.await;\n        fetch(item).await;\n    }\n}\nfn run_callbacks(callbacks: &[fn(&str)], item: &str) {\n    callbacks.iter().for_each(|fetch| {\n        fetch(item);\n    });\n}\n",
        "rs",
    );
    assert_eq!(
        async_and_closure
            .iter()
            .filter(|finding| finding.causes.is_empty())
            .count(),
        2,
        "{async_and_closure:#?}"
    );
    assert!(
        async_and_closure.iter().any(|finding| {
            finding
                .causes
                .first()
                .is_some_and(|c| c.kind == "unresolved-dispatch")
                && finding.message.contains("`fetch`")
        }),
        "{async_and_closure:#?}"
    );

    let top_level_each = project_ext(
        "items.iter().for_each(|item| { example::store::read_row(item); });\n",
        "rs",
    );
    assert_eq!(top_level_each.len(), 1, "{top_level_each:#?}");
    assert!(top_level_each[0].message.contains("<module> → read_row"));

    let for_each_sinks = vec![Sink {
        kind: "store".to_string(),
        module: "example.store".to_string(),
        export: "for_each".to_string(),
    }];
    let for_each_ctx = ctx(&for_each_sinks, Unanalyzable::Advise);
    let for_each_sink = project(
        "worker.rs",
        Some("fn load(items: &[&str]) {\n    for _ in items {\n        example.store.for_each(|_| ());\n    }\n}\n"),
        "rs",
        &for_each_ctx,
    );
    assert_eq!(for_each_sink.len(), 1, "{for_each_sink:#?}");
    assert!(for_each_sink[0].causes.is_empty(), "{for_each_sink:#?}");
    assert!(for_each_sink[0].message.contains("load → for_each"));
}

#[test]
fn parsers_cover_multiline_headers_nested_shadows_and_ruby_if_assignment() {
    let java = project_ext(
        "class Worker {\n    void decl(\n        Row item\n    );\n    void fetch(\n        Row item\n    ) { example.store.read_row(item); }\n    void load(\n        Row[] items\n    )\n    {\n        for (Row item : items) {\n            fetch(item);\n        }\n    }\n}\n",
        "java",
    );
    assert_eq!(java.len(), 1, "{java:#?}");
    assert!(java[0].message.contains("load → fetch → read_row"));

    let go = project_ext(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/query-reached-per-item/language-call-policy-parser-regressions/shadows.go"
    )), "go");
    assert_eq!(go.len(), 1, "{go:#?}");
    assert_eq!(go[0].causes[0].kind, "unresolved-dispatch");
    assert_eq!(go[0].import.as_deref(), Some("fetch"));

    let ruby = project_ext(
        "def load(items, expected)\n  items.each do |item|\n    value = if item == expected\n      1\n    else\n      2\n    end\n    example.store.read_row(item)\n  end\nend\n",
        "rb",
    );
    assert_eq!(ruby.len(), 1, "{ruby:#?}");
    assert!(ruby[0].message.contains("load → read_row"));

    assert!(project_ext("for x in items {}", "txt").is_empty());
}

#[test]
fn saved_fixtures_lock_dotted_exports_and_ruby_elixir_paren_free_calls() {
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
    for (rel, ext, lines) in [
        ("ruby/worker.rb", "rb", [7, 9].as_slice()),
        ("elixir/worker.ex", "ex", [8].as_slice()),
    ] {
        let source = std::fs::read_to_string(gap_root.join(rel)).unwrap();
        let findings = project_ext(&source, ext);
        let proven: Vec<_> = findings
            .iter()
            .filter(|finding| finding.causes.is_empty())
            .map(|finding| finding.line)
            .collect();
        assert_eq!(proven, lines, "{rel}: {findings:#?}");
    }
}
