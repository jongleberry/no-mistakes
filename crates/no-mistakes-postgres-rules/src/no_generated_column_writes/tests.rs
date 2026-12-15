macro_rules! write_fixture {
    ($case:literal) => {
        include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/write-replay/", $case))
    };
}

#[test]
fn policy_options_validate_and_compile() {
    for (yaml, expected) in [
        (
            "triggerMaintainedColumns: ['']\n",
            "option triggerMaintainedColumns: empty column name",
        ),
        (
            "triggerMaintainedColumns: [updated_at, UPDATED_AT]\n",
            "option triggerMaintainedColumns: duplicate entry updated_at",
        ),
        (
            "unanalyzableSql: sometimes\n",
            "unanalyzableSql must be `fail`, `ignore`, or `advise`",
        ),
    ] {
        let options: super::Options = serde_yaml::from_str(yaml).unwrap();
        let Err(error) = super::compile_options(&options) else {
            panic!("expected invalid policy options");
        };
        let error = error.to_string();
        assert!(error.contains(expected), "{error}");
    }
    let options = super::Options {
        sql_include: vec!["migrations/**/*.sql".into()],
        import_specifier: Some("@example/db".into()),
        executor_names: vec!["run".into()],
        unanalyzable_sql: "advise".into(),
        ..Default::default()
    };
    let compiled = super::compile_options(&options).unwrap();
    assert_eq!(compiled.schema.sql_include, ["migrations/**/*.sql"]);
    assert_eq!(compiled.embedded.import_specifier, "@example/db");
    assert_eq!(compiled.embedded.executor_names, ["run"]);
    assert!(compiled.advise_unanalyzable);
    assert!(!compiled.fail_unanalyzable);
}

#[test]
fn generated_message_shape() {
    let message = super::finding("src/q.ts", 4, "items", "created_at").message;
    assert!(message.contains("src/q.ts:4"));
    assert!(message.contains("items.created_at"));
    assert!(message.contains("source column"));
}
