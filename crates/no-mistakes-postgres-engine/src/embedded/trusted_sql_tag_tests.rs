use super::{extract_embedded_sql_from_source, EmbeddedSqlKind, EmbeddedSqlOptions, TrustedSqlTag};
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-facts/embedded")
        .join(name)
}

fn tags(module: &str, name: &str) -> EmbeddedSqlOptions {
    EmbeddedSqlOptions::configured("@example/db", &[]).with_trusted_sql_tags(&[TrustedSqlTag {
        module: module.to_string(),
        name: name.to_string(),
    }])
}

fn calls(name: &str, options: &EmbeddedSqlOptions) -> Vec<super::EmbeddedSqlCall> {
    let path = fixture(name);
    let source = std::fs::read_to_string(&path).expect("fixture");
    extract_embedded_sql_from_source(&path, &source, options).calls
}

fn kind(name: &str, options: &EmbeddedSqlOptions) -> EmbeddedSqlKind {
    let calls = calls(name, options);
    assert_eq!(calls.len(), 1, "{name}: {calls:?}");
    calls[0].kind
}

#[test]
fn named_import_is_analyzed_only_when_the_option_is_present() {
    let absent = EmbeddedSqlOptions::configured("@example/db", &[]);
    assert_eq!(
        kind("trusted-sql-tag-named.ts", &absent),
        EmbeddedSqlKind::Dynamic
    );
    let calls = calls("trusted-sql-tag-named.ts", &tags("@example/db", "sql"));
    assert_eq!(calls[0].kind, EmbeddedSqlKind::Inline);
    assert_eq!(
        calls[0].sql_text.as_deref(),
        Some("\n    SELECT id\n    FROM documents\n    WHERE account_id = sql_placeholder_1\n  ")
    );
}

#[test]
fn renamed_local_binding_is_trusted() {
    let calls = calls("trusted-sql-tag-renamed.ts", &tags("@example/db", "sql"));
    assert_eq!(calls[0].kind, EmbeddedSqlKind::Inline);
    assert!(
        calls[0]
            .sql_text
            .as_deref()
            .unwrap()
            .contains("sql_placeholder_1"),
        "{calls:?}"
    );
}

#[test]
fn subpath_matches_and_a_sibling_prefix_does_not() {
    let options = tags("@example/db", "sql");
    assert_eq!(
        kind("trusted-sql-tag-subpath.ts", &options),
        EmbeddedSqlKind::Inline
    );
    assert_eq!(
        kind("trusted-sql-tag-sibling.ts", &options),
        EmbeddedSqlKind::Dynamic
    );
}

#[test]
fn other_module_default_import_and_wrong_export_stay_untrusted() {
    let options = tags("@example/db", "sql");
    for name in [
        "trusted-sql-tag-other-module.ts",
        "trusted-sql-tag-default.ts",
        "trusted-sql-tag-wrong-export.ts",
    ] {
        assert_eq!(kind(name, &options), EmbeddedSqlKind::Dynamic, "{name}");
    }
}

#[test]
fn shadowed_local_and_type_only_import_fail_closed() {
    let options = tags("@example/db", "sql");
    assert_eq!(
        kind("trusted-sql-tag-shadowed.ts", &options),
        EmbeddedSqlKind::Dynamic
    );
    assert_eq!(
        kind("trusted-sql-tag-type-only.ts", &options),
        EmbeddedSqlKind::Dynamic
    );
}

#[test]
fn empty_module_or_name_matches_nothing() {
    assert_eq!(
        kind("trusted-sql-tag-named.ts", &tags("", "sql")),
        EmbeddedSqlKind::Dynamic
    );
    assert_eq!(
        kind("trusted-sql-tag-named.ts", &tags("@example/db", "")),
        EmbeddedSqlKind::Dynamic
    );
}

#[test]
fn member_path_uses_the_unshadowed_import_only() {
    use EmbeddedSqlKind::{Dynamic, Inline};
    let kinds = |name| {
        calls("trusted-member.ts", &tags("@example/db", name))
            .into_iter()
            .map(|call| call.kind)
            .collect::<Vec<_>>()
    };
    assert_eq!(kinds("sql.unsafe"), [Inline, Dynamic, Dynamic]);
    assert_eq!(kinds("sql"), [Dynamic, Dynamic, Dynamic]);
}

#[test]
fn member_replacement_and_intrinsic_shadowing() {
    let calls = calls("member-replacement.ts", &tags("@example/db", "sql.unsafe"));
    assert_eq!(calls.len(), 4);
    assert_eq!(calls[0].kind, EmbeddedSqlKind::Dynamic);
    assert_eq!(calls[1].kind, EmbeddedSqlKind::Inline);
    assert_eq!(calls[2].kind, EmbeddedSqlKind::Dynamic);
    assert_eq!(calls[3].kind, EmbeddedSqlKind::Dynamic);
    assert_eq!(calls[3].variants[0].sql_text, "SELECT 1; DELETE FROM users");
}

#[test]
fn member_replacement_invalidates_annotation_paths() {
    let path = fixture("member-replacement.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    for (name, trusted) in [
        ("unsafe", false),
        ("tools.sql", false),
        ("second", false),
        ("nested.unsafe", false),
        ("nested.stable", true),
        ("changed", false),
        ("nested.replaced", false),
        ("dynamic.unsafe", false),
        ("stable", true),
    ] {
        let options = tags("@example/db", &format!("sql.{name}"));
        let facts = no_mistakes_ts_facts::ast::with_program(&path, &source, |program, _| {
            crate::query_annotation::collect(program, &source, &options)
        })
        .unwrap();
        assert_eq!(facts.trusts_loop_tag(&format!("tag.{name}")), trusted);
    }
}

#[test]
fn unlisted_siblings_can_splice_sql_without_becoming_trusted_tags() {
    use EmbeddedSqlKind::{Dynamic, Inline};
    let calls = calls("member-siblings.ts", &tags("@example/db", "sql.unsafe"));
    let kinds: Vec<_> = calls.iter().map(|call| call.kind).collect();
    assert_eq!(&kinds[..5], [Dynamic, Dynamic, Dynamic, Dynamic, Inline]);
    // Renamed, chained and namespace factories splice SQL. None gains tag trust.
    assert_eq!(&kinds[5..9], [Dynamic, Dynamic, Dynamic, Dynamic]);
    // A function result, unrelated namespace export and shadowed tag stay binds.
    assert_eq!(&kinds[9..], [Inline, Inline, Inline]);
    for call in &calls[9..] {
        assert_eq!(call.sql_text.as_deref(), Some("SELECT sql_placeholder_1"));
    }
}
