use super::*;

fn compile_options(options: &Options) -> Result<CompiledOptions> {
    compile_with_scope(options, || Ok(())).map(|(_, policy)| policy)
}

#[test]
fn policy_options_validate_and_compile_embedded_selection() {
    let Err(error) = compile_options(&Options::default()) else {
        panic!("expected missing testGlobs to fail");
    };
    assert!(error.to_string().contains("testGlobs must list"), "{error}");
    let Err(error) = compile_options(&Options {
        test_globs: vec!["tests/**/*.test.ts".into()],
        unanalyzable_sql: "sometimes".into(),
        ..Default::default()
    }) else {
        panic!("expected invalid unanalyzableSql to fail");
    };
    assert!(error.to_string().contains("unanalyzableSql"), "{error}");
    let compiled = compile_options(&Options {
        test_globs: vec!["tests/**/*.test.ts".into()],
        import_specifier: "@example/db".into(),
        executor_names: vec!["run".into()],
        unanalyzable_sql: "advise".into(),
        ..Default::default()
    })
    .unwrap();
    assert_eq!(compiled.embedded.import_specifier, "@example/db");
    assert_eq!(compiled.embedded.executor_names, ["run"]);
    assert!(compiled.advise_unanalyzable);
    assert!(!compiled.fail_unanalyzable);
}

#[test]
fn only_requested_database_mutations_match() {
    for kind in [
        "CREATE FUNCTION",
        "ALTER TYPE",
        "DROP MATERIALIZED VIEW",
        "ALTER SYSTEM",
        "TRUNCATE",
    ] {
        assert!(banned_kind(kind), "{kind}");
    }
    for kind in ["INSERT", "UPDATE", "COMMENT", "CREATE ROLE", "DROP POLICY"] {
        assert!(!banned_kind(kind), "{kind}");
    }
}
