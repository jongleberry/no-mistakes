use crate::{
    extract_embedded_sql_from_source, EmbeddedSqlCall, EmbeddedSqlKind, EmbeddedSqlOptions,
    TrustedSqlTag,
};
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-facts/embedded")
        .join(name)
}

fn options() -> EmbeddedSqlOptions {
    EmbeddedSqlOptions::configured("@example/db", &[]).with_trusted_sql_tags(&[TrustedSqlTag {
        module: "@example/db".into(),
        name: "sql".into(),
    }])
}

fn calls(name: &str) -> Vec<EmbeddedSqlCall> {
    let path = fixture(name);
    let source = std::fs::read_to_string(&path).expect("fixture");
    extract_embedded_sql_from_source(&path, &source, &options()).calls
}

#[test]
fn import_from_the_configured_module_is_trusted() {
    let calls = calls("configured-sql-tag-trusted.ts");
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!(calls[0].kind, EmbeddedSqlKind::Inline);
    assert!(!calls[0].poisoned_member, "{calls:?}");
    assert_eq!(
        calls[0].sql_text.as_deref(),
        Some("\n    SELECT id\n    FROM documents\n    WHERE account_id = sql_placeholder_1\n  ")
    );
}

#[test]
fn local_sql_helper_stays_unanalyzable() {
    let calls = calls("configured-sql-tag-local-helper.ts");
    assert_eq!(calls.len(), 1, "the call must stay a candidate: {calls:?}");
    assert_eq!(calls[0].kind, EmbeddedSqlKind::Dynamic);
}

#[test]
fn sql_imported_from_an_unconfigured_package_stays_unanalyzable() {
    let calls = calls("configured-sql-tag-unconfigured.ts");
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!(calls[0].kind, EmbeddedSqlKind::Dynamic);
}

#[test]
fn shadowed_sql_parameter_is_not_the_configured_binding() {
    let calls = calls("configured-sql-tag-shadowed-param.ts");
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert_eq!(calls[0].kind, EmbeddedSqlKind::Inline);
    assert!(calls[0]
        .sql_text
        .as_deref()
        .unwrap()
        .contains("sql_placeholder_1"));
    assert_eq!(calls[1].kind, EmbeddedSqlKind::Dynamic);
}

#[test]
fn cased_sql_export_from_sql_template_strings_stays_trusted() {
    let calls = calls("configured-sql-tag-cased-export.ts");
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!(calls[0].kind, EmbeddedSqlKind::Inline);
    assert!(!calls[0].poisoned_member, "{calls:?}");
    assert!(calls[0].sql_text.as_deref().unwrap().contains("$1"));
}

#[test]
fn renamed_sql_export_from_sql_template_strings_stays_unanalyzable() {
    let calls = calls("configured-sql-tag-renamed-export.ts");
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!(calls[0].kind, EmbeddedSqlKind::Dynamic);
}
