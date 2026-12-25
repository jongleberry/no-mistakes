use super::*;
use no_mistakes_postgres_sql::migration::{SUPPORTED_KINDS, TRANSACTION_CONTROL_KINDS};

fn compile_options(opts: &Options) -> anyhow::Result<CompiledOptions> {
    compile_with_scope(opts, || Ok(())).map(|(_, policy)| policy)
}

#[test]
fn option_defaults_use_schema_sql_include_and_supported_kinds() {
    let compiled = compile_options(&Options::default()).unwrap();
    assert_eq!(
        compiled.schema.sql_include,
        no_mistakes_postgres_engine::PostgresSchemaOptions::default().sql_include
    );
    for kind in DEFAULT_BANNED {
        assert!(compiled.banned.contains(*kind), "{kind}");
    }
    assert_eq!(compiled.banned.len(), DEFAULT_BANNED.len());
    assert!(compiled.clauses.is_empty());
}

#[test]
fn omitted_statement_bans_preserve_exactly_the_default_set() {
    let options: Options = serde_yaml::from_str(include_str!(
        "../../../../test-cases/rules/postgres-sql-statement-policy/fixture/option-defaults/omitted.yaml"
    ))
    .unwrap();
    let compiled = compile_options(&options).unwrap();
    assert_eq!(compiled.banned.len(), DEFAULT_BANNED.len());
    for kind in DEFAULT_BANNED {
        assert!(compiled.banned.contains(*kind), "{kind}");
    }
}

#[test]
fn empty_statement_bans_preserve_setting_bans() {
    let options: Options = serde_yaml::from_str(include_str!(
        "../../../../test-cases/rules/postgres-sql-statement-policy/fixture/option-defaults/empty.yaml"
    ))
    .unwrap();
    let compiled = compile_options(&options).unwrap();
    assert!(compiled.banned.is_empty(), "{:?}", compiled.banned);
    assert_eq!(compiled.settings.len(), 1);
    assert!(compiled.settings.contains("session_replication_role"));
}

#[test]
fn null_statement_bans_remain_invalid() {
    assert!(serde_yaml::from_str::<Options>(include_str!(
        "../../../../test-cases/rules/postgres-sql-statement-policy/fixture/option-defaults/null.yaml"
    ))
    .is_err());
}

#[test]
fn ddl_expands_exactly_supported_kinds_and_unknown_values_error() {
    let compiled = compile_options(&Options {
        banned_statements: vec!["DdL".into()],
        ..Default::default()
    })
    .unwrap();
    assert_eq!(compiled.banned.len(), 29);
    for kind in SUPPORTED_KINDS {
        assert!(compiled.banned.contains(*kind));
    }
    for invalid in ["dml", "CREATE FOO", ""] {
        let error = compile_options(&Options {
            banned_statements: vec![invalid.into()],
            ..Default::default()
        })
        .err()
        .unwrap();
        assert!(
            error.to_string().contains("unknown bannedStatements"),
            "{error}"
        );
    }
    let normalized = compile_options(&Options {
        banned_statements: vec![" create   database ".into()],
        ..Default::default()
    })
    .unwrap();
    assert!(normalized.banned.contains("CREATE DATABASE"));
}

#[test]
fn transaction_control_group_expands_all_kinds_without_widening_ddl() {
    let compiled = compile_options(&Options {
        banned_statements: vec!["Transaction-Control".into()],
        ..Default::default()
    })
    .unwrap();
    assert_eq!(compiled.banned.len(), 8);
    for kind in TRANSACTION_CONTROL_KINDS {
        assert!(compiled.banned.contains(*kind), "missing {kind}");
    }
    let ddl = compile_options(&Options {
        banned_statements: vec!["ddl".into()],
        ..Default::default()
    })
    .unwrap();
    for kind in TRANSACTION_CONTROL_KINDS {
        assert!(!ddl.banned.contains(*kind), "ddl must not include {kind}");
    }
    let normalized = compile_options(&Options {
        banned_statements: vec![
            " start   transaction ".into(),
            " rollback  to  savepoint ".into(),
            " release   savepoint ".into(),
        ],
        ..Default::default()
    })
    .unwrap();
    assert!(normalized.banned.contains("START TRANSACTION"));
    assert!(normalized.banned.contains("ROLLBACK TO SAVEPOINT"));
    assert!(normalized.banned.contains("RELEASE SAVEPOINT"));
}

#[test]
fn raw_sql_literal_options_default_off_and_validate_exempt_calls() {
    let default = compile_options(&Options::default()).unwrap();
    assert!(!default.report_raw_sql_literals);
    assert!(default.raw_sql_exempt_calls.is_empty());

    let valid: Options = serde_yaml::from_str(
        r#"
reportRawSqlLiterals: true
rawSqlExemptCalls:
  - name: expect
  - module: "@example/parser"
    name: parseSql
  - name: " expect "
"#,
    )
    .unwrap();
    let compiled = compile_options(&valid).unwrap();
    assert!(compiled.report_raw_sql_literals);
    assert_eq!(
        compiled.raw_sql_exempt_calls,
        vec![
            RawSqlExemptCall {
                module: None,
                name: "expect".into(),
            },
            RawSqlExemptCall {
                module: Some("@example/parser".into()),
                name: "parseSql".into(),
            },
        ]
    );

    for bad in [
        "rawSqlExemptCalls: [{ name: '' }]",
        "rawSqlExemptCalls: [{ name: 'expect.' }]",
        "rawSqlExemptCalls: [{ name: 'a..b' }]",
        "rawSqlExemptCalls: [{ name: 'not valid' }]",
        "rawSqlExemptCalls: [{ module: '  ', name: 'parseSql' }]",
    ] {
        let opts: Options = serde_yaml::from_str(bad).unwrap();
        let err = compile_options(&opts).err().unwrap();
        assert!(
            err.to_string().contains("rawSqlExemptCalls"),
            "{bad}: {err}"
        );
    }
}
