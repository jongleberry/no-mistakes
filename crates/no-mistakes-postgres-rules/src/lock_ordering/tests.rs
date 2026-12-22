macro_rules! fixture_input {
    ($name:literal) => {
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../test-cases/rules/postgres-lock-ordering/unit-fixture/",
            $name
        ))
    };
}
use super::directive::{
    comment_contains_directive, contains_for_update, has_safe_variant_directive,
    DEFAULT_SAFE_DIRECTIVE,
};
use super::*;
#[test]
fn missing_sql_text_is_ignored() {
    let compiled = compile_options(&Options::default()).unwrap();
    let call = no_mistakes_postgres_engine::EmbeddedSqlCall {
        variants: Vec::new(),
        line: 1,
        callee: "query".to_string(),
        sql_text: None,
        ..Default::default()
    };
    assert!(
        findings_for_prepared_call("src/lock.ts", false, &call, &compiled, None, None).is_empty()
    );
}

#[test]
fn compile_options_honor_overrides() {
    let compiled = compile_options(&Options {
        import_specifier: "@other/db".to_string(),
        executor_names: vec!["write".to_string(), "run".to_string(), "write".to_string()],
        safe_directive: "ordered-locks".to_string(),
        schema_catalog_path: "schema.json".to_string(),
        ..Default::default()
    })
    .unwrap();
    assert_eq!(compiled.embedded.import_specifier, "@other/db");
    assert_eq!(compiled.embedded.executor_names, ["run", "write"]);
    assert_eq!(compiled.safe_directive, "ordered-locks");
    assert_eq!(compiled.schema_catalog_path.as_deref(), Some("schema.json"));
}

#[test]
fn empty_safe_directive_does_not_match_everything() {
    assert!(!has_safe_variant_directive(
        false,
        fixture_input!("marker.sql"),
        "",
    ));
}

#[test]
fn sql_comment_spellings() {
    assert!(comment_contains_directive(
        "/* deadlock-safe without closer",
        DEFAULT_SAFE_DIRECTIVE,
    ));
    assert!(comment_contains_directive(
        "-- deadlock-safe line comment",
        DEFAULT_SAFE_DIRECTIVE,
    ));
    assert!(!comment_contains_directive(
        "deadlock-safe outside a comment",
        DEFAULT_SAFE_DIRECTIVE,
    ));
    assert!(!comment_contains_directive(
        "/* other */ leftover",
        DEFAULT_SAFE_DIRECTIVE,
    ));
    assert!(!comment_contains_directive(
        "-- other\nleftover",
        DEFAULT_SAFE_DIRECTIVE,
    ));
}

#[test]
fn compile_options_fill_defaults() {
    let compiled = compile_options(&Options::default()).unwrap();
    assert_eq!(
        compiled.embedded.import_specifier,
        EmbeddedSqlOptions::default().import_specifier
    );
    assert_eq!(
        compiled.embedded.executor_names,
        EmbeddedSqlOptions::default().executor_names
    );
    assert_eq!(compiled.safe_directive, DEFAULT_SAFE_DIRECTIVE);
}

#[test]
fn contains_for_update_is_case_insensitive() {
    assert!(contains_for_update(fixture_input!("lowercase.sql")));
    assert!(!contains_for_update(fixture_input!("read.sql")));
}

#[test]
fn findings_for_prepared_call_reports_unparseable_when_variant_locations_are_missing() {
    let opts = compile_options(&Options::default()).unwrap();
    let call = no_mistakes_postgres_engine::EmbeddedSqlCall {
        line: 4,
        sql_text: Some(fixture_input!("prepared.sql").into()),
        ..Default::default()
    };

    let prepared = no_mistakes_postgres_engine::SqlStatementFileFacts::default();
    let findings = super::scan::findings_for_prepared_call(
        "src/lock.ts",
        false,
        &call,
        &opts,
        None,
        Some(&prepared),
    );
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].target.as_deref(), Some("unparseable"));
}

#[test]
fn unanalyzable_option_defaults_to_fail_and_rejects_unknown_modes() {
    assert!(
        compile_options(&Options::default())
            .unwrap()
            .fail_unanalyzable
    );
    let ignore = Options {
        unanalyzable_sql: "ignore".to_string(),
        ..Default::default()
    };
    assert!(!compile_options(&ignore).unwrap().fail_unanalyzable);
    let invalid = Options {
        unanalyzable_sql: "sometimes".to_string(),
        ..Default::default()
    };
    let error = compile_options(&invalid).err().unwrap();
    assert!(
        error.to_string().contains(
            "postgres-lock-ordering: unanalyzableSql must be `fail`, `ignore`, or `advise`"
        ),
        "{error}"
    );
}
