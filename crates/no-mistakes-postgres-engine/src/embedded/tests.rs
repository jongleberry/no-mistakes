use super::{
    extract_embedded_sql_from_program, extract_embedded_sql_from_source, EmbeddedSqlFileFacts,
    EmbeddedSqlKind, EmbeddedSqlOptions,
};
use oxc_allocator::Allocator;
use oxc_span::SourceType;
use std::path::{Path, PathBuf};

pub(super) fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-facts/embedded")
        .join(name)
}

pub(super) fn read_fixture(name: &str) -> String {
    std::fs::read_to_string(fixture(name)).expect("fixture")
}

fn extract(name: &str) -> EmbeddedSqlFileFacts {
    extract_from_path(&fixture(name))
}

pub(super) fn extract_from_path(path: &Path) -> EmbeddedSqlFileFacts {
    extract_embedded_sql_from_source(
        path,
        &std::fs::read_to_string(path).expect("fixture"),
        &EmbeddedSqlOptions::configured("@example/db", &[]),
    )
}

#[test]
fn tagged_template_uses_placeholder_convention() {
    let facts = extract("tagged-template.ts");
    assert_eq!(facts.executor_bindings, ["query"]);
    let call = facts
        .calls
        .iter()
        .find(|call| call.callee == "query")
        .unwrap();
    assert_eq!(
        call.sql_text.as_deref(),
        Some("SELECT id FROM users WHERE id = $1")
    );
}

#[test]
fn template_literal_interpolations_are_numbered() {
    let facts = extract("interpolation.ts");
    assert_eq!(
        facts.calls[0].sql_text.as_deref(),
        Some("SELECT * FROM items WHERE id = sql_placeholder_1 AND status = sql_placeholder_2")
    );
}

#[test]
fn string_literal_query_is_preserved() {
    let facts = extract("string-literal.ts");
    assert_eq!(
        facts.calls[0].sql_text.as_deref(),
        Some("SELECT count(*) FROM users")
    );
}

#[test]
fn aliased_executor_import_binds_local_name() {
    let facts = extract("aliased-import.ts");
    assert_eq!(facts.executor_bindings, ["q"]);
    assert_eq!(facts.calls[0].callee, "q");
    assert_eq!(
        facts.calls[0].sql_text.as_deref(),
        Some("SELECT id FROM accounts")
    );
}

#[test]
fn with_transaction_binds_query() {
    let facts = extract("with-transaction.ts");
    assert_eq!(facts.executor_bindings, ["query"]);
    assert_eq!(
        facts.calls[0].sql_text.as_deref(),
        Some("INSERT INTO t (id) VALUES ($1)")
    );
}

#[test]
fn missing_specifier_has_no_executor_bindings() {
    let facts = extract("missing-specifier.ts");
    assert!(facts.executor_bindings.is_empty());
    assert!(facts.calls.iter().all(|call| call.callee != "query"
        || call.sql_text.is_none()
        || facts.executor_bindings.contains(&call.callee)));
    assert!(facts.calls.is_empty());
}

#[test]
fn identifier_bindings_and_member_query_calls() {
    let facts = extract("identifier-binding.ts");
    let by_sql = |needle: &str| {
        facts
            .calls
            .iter()
            .find(|call| call.sql_text.as_deref() == Some(needle))
            .unwrap()
    };
    assert_eq!(
        by_sql("SELECT name FROM users WHERE id = sql_placeholder_1").callee,
        "query"
    );
    assert_eq!(by_sql("SELECT 2").callee, "read");
    assert_eq!(facts.calls.len(), 3);
}

#[test]
fn with_transaction_options_and_arrow_call() {
    let facts = extract("with-transaction-options.ts");
    assert_eq!(facts.executor_bindings, ["query"]);
    assert_eq!(
        facts.calls[0].sql_text.as_deref(),
        Some("SELECT sql_placeholder_1")
    );
}

#[test]
fn custom_specifier_and_executor_names() {
    let source = "import { run as r, withTransaction } from '@app/db'\nrun('no')\nr('yes')\n";
    let options = EmbeddedSqlOptions {
        import_specifier: "@app/db".to_string(),
        executor_names: vec!["run".to_string()],
        ..Default::default()
    };
    let facts = extract_embedded_sql_from_source(Path::new("custom.ts"), source, &options);
    assert!(facts.executor_bindings.iter().any(|name| name == "r"));
    assert!(facts.executor_bindings.iter().any(|name| name == "query"));
    assert_eq!(
        facts
            .calls
            .iter()
            .map(|c| c.callee.as_str())
            .collect::<Vec<_>>(),
        ["r"]
    );
}

#[test]
fn configured_namespace_query_is_proven_but_default_import_is_not() {
    let facts = extract("namespace-default-import.ts");
    assert!(facts.executor_bindings.is_empty());
    assert_eq!(facts.calls.len(), 1);
    assert_eq!(facts.calls[0].line, 4);
    assert_eq!(facts.calls[0].sql_text.as_deref(), Some("SELECT 2"));
}

#[test]
fn type_only_and_empty_imports_do_not_bind() {
    let source = "import type { query } from '@example/db'\nimport { type read } from '@example/db'\nimport '@example/db'\nquery('SELECT 1')\n";
    let facts = extract_embedded_sql_from_source(
        Path::new("types.ts"),
        source,
        &EmbeddedSqlOptions::configured("@example/db", &[]),
    );
    assert!(facts.executor_bindings.is_empty());
    assert!(facts.calls.is_empty());
}

#[test]
fn spread_and_non_query_members_are_ignored() {
    let source = "import { query } from '@example/db'\nquery(...sql)\nfoo.bar('no')\nclient['other']('no')\nclient[key]('no')\n";
    let facts = extract_embedded_sql_from_source(
        Path::new("spread.ts"),
        source,
        &EmbeddedSqlOptions::configured("@example/db", &[]),
    );
    assert_eq!(facts.calls.len(), 1);
    assert!(facts.calls[0].sql_text.is_none());
}

#[test]
fn computed_template_query_key_is_detected() {
    let source = "const client = { query: (sql: string) => sql }\nclient[`query`]('SELECT 9')\n";
    let facts = extract_embedded_sql_from_source(
        Path::new("computed.ts"),
        source,
        &EmbeddedSqlOptions::configured("", &["query".into()]),
    );
    assert_eq!(facts.calls[0].sql_text.as_deref(), Some("SELECT 9"));
}

#[test]
fn unknown_extension_falls_back_to_typescript() {
    let facts = extract_embedded_sql_from_source(
        Path::new("no-extension"),
        "import { query } from '@example/db'\nquery('SELECT 5')\n",
        &EmbeddedSqlOptions::configured("@example/db", &[]),
    );
    assert_eq!(facts.calls[0].sql_text.as_deref(), Some("SELECT 5"));
}

#[test]
fn destructured_bindings_and_exported_consts_are_recorded() {
    let source = "import { query } from '@example/db'\nexport const q = 'SELECT exported'\nconst { skipped } = { skipped: 'no' }\nquery(q)\n";
    let facts = extract_embedded_sql_from_source(
        Path::new("export.ts"),
        source,
        &EmbeddedSqlOptions::configured("@example/db", &[]),
    );
    assert_eq!(facts.calls[0].sql_text.as_deref(), Some("SELECT exported"));
}

#[test]
fn extract_from_program_matches_source_entry() {
    let allocator = Allocator::default();
    let path = Path::new("prog.ts");
    let source = "import { write } from '@example/db'\nwrite('SELECT 8')\n";
    let parsed = no_mistakes_ts_facts::ast::parse(path, &allocator, source, SourceType::ts());
    let facts = extract_embedded_sql_from_program(
        path,
        &parsed.program,
        source,
        &EmbeddedSqlOptions::configured("@example/db", &[]),
    );
    assert_eq!(facts.executor_bindings, ["write"]);
    assert_eq!(facts.calls[0].sql_text.as_deref(), Some("SELECT 8"));
}

#[test]
fn immutable_const_sql_is_analyzable() {
    let facts = extract("immutable-local.ts");
    assert_eq!(facts.calls[0].kind, EmbeddedSqlKind::ImmutableLocal);
    assert!(facts.calls[0]
        .sql_text
        .as_deref()
        .unwrap()
        .contains("topics"));
}

#[test]
fn static_concat_is_composed() {
    let facts = extract("composed-concat.ts");
    assert_eq!(facts.calls[0].kind, EmbeddedSqlKind::Composed);
    assert_eq!(
        facts.calls[0].sql_text.as_deref(),
        Some("SELECT id FROM topics")
    );
}

#[test]
fn append_static_fragment_is_composed() {
    let facts = extract("composed-append.ts");
    assert_eq!(facts.calls[0].kind, EmbeddedSqlKind::Composed);
    assert_eq!(
        facts.calls[0].sql_text.as_deref(),
        Some("SELECT id FROM topics WHERE id = 1")
    );
}

#[test]
fn reassigned_let_is_dynamic() {
    let facts = extract("dynamic-let.ts");
    assert_eq!(facts.calls[0].kind, EmbeddedSqlKind::Dynamic);
}

#[test]
fn concat_fragments_and_non_const_inits_are_classified() {
    let nested = extract("composed-concat-nested.ts");
    assert_eq!(nested.calls[0].kind, EmbeddedSqlKind::Composed);
    assert_eq!(
        nested.calls[0].sql_text.as_deref(),
        Some("SELECT id FROM topics")
    );
    assert_eq!(
        extract("composed-concat-templates.ts").calls[0].kind,
        EmbeddedSqlKind::Composed
    );
    assert_eq!(
        extract("composed-concat-tagged.ts").calls[0].kind,
        EmbeddedSqlKind::Composed
    );
    assert_eq!(
        extract("composed-concat-let.ts").calls[0].kind,
        EmbeddedSqlKind::Dynamic
    );
    assert_eq!(
        extract("composed-concat-dynamic.ts").calls[0].kind,
        EmbeddedSqlKind::Dynamic
    );
    assert_eq!(
        extract("composed-concat-minus.ts").calls[0].kind,
        EmbeddedSqlKind::Dynamic
    );
    assert_eq!(
        extract("let-uninitialized.ts").calls[0].kind,
        EmbeddedSqlKind::Dynamic
    );
    assert_eq!(
        extract("export-const-sql.ts").calls[0].kind,
        EmbeddedSqlKind::ImmutableLocal
    );
    assert_eq!(
        extract("destructure-sql.ts").calls[0].kind,
        EmbeddedSqlKind::Dynamic
    );
    assert_eq!(
        extract("template-dynamic-init.ts").calls[0].kind,
        EmbeddedSqlKind::Dynamic
    );
}

#[test]
fn append_non_static_and_non_append_members_are_dynamic_or_unchanged() {
    for name in [
        "composed-append-spread.ts",
        "composed-append-dynamic-arg.ts",
        "composed-append-empty.ts",
    ] {
        assert_eq!(
            extract(name).calls[0].kind,
            EmbeddedSqlKind::Dynamic,
            "{name}"
        );
    }
    assert_eq!(
        extract("composed-append-other-method.ts").calls[0].kind,
        EmbeddedSqlKind::ImmutableLocal
    );
    assert_eq!(
        extract("composed-append-non-ident.ts").calls[0].kind,
        EmbeddedSqlKind::ImmutableLocal
    );
    assert_eq!(
        extract("composed-append-on-dynamic.ts").calls[0].kind,
        EmbeddedSqlKind::Dynamic
    );
    assert_eq!(
        extract("composed-append-function.ts").calls[0].kind,
        EmbeddedSqlKind::Dynamic
    );
    assert_eq!(
        extract("composed-append-unknown.ts").calls[0].kind,
        EmbeddedSqlKind::ImmutableLocal
    );
}

#[test]
fn inline_tagged_and_interpolated_calls_are_not_identifier_bindings() {
    // A free `sql` identifier is not a configured tag, so both forms stay dynamic.
    let tagged = extract_embedded_sql_from_source(
        Path::new("inline-tagged.ts"),
        "import { query } from '@example/db'\nquery(sql`SELECT 1`)\n",
        &EmbeddedSqlOptions::configured("@example/db", &[]),
    );
    assert_eq!(tagged.calls[0].kind, EmbeddedSqlKind::Dynamic);
    let interpolated = extract_embedded_sql_from_source(
        Path::new("inline-template.ts"),
        "import { query } from '@example/db'\nquery(`SELECT ${id}`)\n",
        &EmbeddedSqlOptions::configured("@example/db", &[]),
    );
    assert_eq!(interpolated.calls[0].kind, EmbeddedSqlKind::Dynamic);
    let raw = extract_embedded_sql_from_source(
        Path::new("inline-raw.ts"),
        "import { query } from '@example/db'\nquery(String.raw`SELECT ${table}`)\n",
        &EmbeddedSqlOptions::configured("@example/db", &[]),
    );
    assert_eq!(raw.calls[0].kind, EmbeddedSqlKind::Dynamic);
    let raw_static = extract_embedded_sql_from_source(
        Path::new("inline-raw-static.ts"),
        "import { query } from '@example/db'\nquery(String.raw`SELECT 1`)\n",
        &EmbeddedSqlOptions::configured("@example/db", &[]),
    );
    assert_eq!(raw_static.calls[0].kind, EmbeddedSqlKind::Inline);
    let raw_escaped = extract_embedded_sql_from_source(
        Path::new("inline-raw-escaped.ts"),
        "import { query } from '@example/db'\nquery(String.raw`SELECT 1\\nFROM topics`)\n",
        &EmbeddedSqlOptions::configured("@example/db", &[]),
    );
    assert_eq!(raw_escaped.calls[0].kind, EmbeddedSqlKind::Inline);
    assert_eq!(
        raw_escaped.calls[0].sql_text.as_deref(),
        Some("SELECT 1\\nFROM topics")
    );
    let sql_param = extract_embedded_sql_from_source(
        Path::new("inline-sql-param.ts"),
        "import { query } from '@example/db'\nquery(sql`SELECT ${id}`)\n",
        &EmbeddedSqlOptions::configured("@example/db", &[]),
    );
    assert_eq!(sql_param.calls[0].kind, EmbeddedSqlKind::Dynamic);
}

#[test]
fn unconfigured_executors_and_members_are_not_selected() {
    let path = fixture("executor-opt-in.ts");
    let source = read_fixture("executor-opt-in.ts");
    for (options, count) in [
        (EmbeddedSqlOptions::default(), 0),
        (EmbeddedSqlOptions::configured("", &["read".into()]), 1),
        (EmbeddedSqlOptions::configured("", &["query".into()]), 5),
        (EmbeddedSqlOptions::configured("@example/db", &[]), 2),
        (
            EmbeddedSqlOptions {
                import_specifier: "@example/db".into(),
                ..EmbeddedSqlOptions::default()
            },
            2,
        ),
        (
            EmbeddedSqlOptions::configured("@example/db", &["run".into()]),
            0,
        ),
    ] {
        let facts = extract_embedded_sql_from_source(&path, &source, &options);
        assert_eq!(facts.calls.len(), count, "{options:?}");
    }
}
