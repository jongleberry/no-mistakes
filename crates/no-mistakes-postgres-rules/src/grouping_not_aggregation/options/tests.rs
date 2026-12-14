use super::{compile_options, RuleOptions};

#[test]
fn invalid_sql_modes_are_rejected_and_advisory_aliases_compile() {
    let invalid: RuleOptions = serde_yaml::from_str("unanalyzableSql: sideways\n").unwrap();
    let error = compile_options(&invalid).err().unwrap().to_string();
    assert!(error.contains("unanalyzableSql must be"), "{error}");

    for mode in ["", "fail", "ignore", "advise", "report", " REPORT "] {
        let opts = RuleOptions {
            unanalyzable_sql: mode.into(),
            ..RuleOptions::default()
        };
        compile_options(&opts).unwrap();
    }
}

#[test]
fn invalid_globs_are_rejected_and_locked_sql_include_is_preserved() {
    for (yaml, expected) in [
        ("sqlInclude: ['[']\n", "sqlInclude"),
        ("include: ['[']\n", "include"),
        ("exclude: ['[']\n", "exclude"),
    ] {
        let opts: RuleOptions = serde_yaml::from_str(yaml).unwrap();
        let error = compile_options(&opts).err().unwrap().to_string();
        assert!(error.contains(expected), "{error}");
    }

    let locked: RuleOptions =
        serde_yaml::from_str("sqlInclude: []\nsqlIncludeLocked: true\n").unwrap();
    let compiled = compile_options(&locked).unwrap();
    assert!(compiled.schema.sql_include.is_empty());

    let unlocked: RuleOptions = serde_yaml::from_str(
        "schemaCatalogPath: schema.json\nsqlInclude: ['raw/**/*.sql']\nimportSpecifier: db\n",
    )
    .unwrap();
    let compiled = compile_options(&unlocked).unwrap();
    assert_eq!(compiled.schema_catalog_path, "schema.json");
    assert_eq!(compiled.schema.sql_include, vec!["raw/**/*.sql"]);
    assert_eq!(compiled.embedded.import_specifier, "db");
}
