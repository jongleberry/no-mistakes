use super::tests::{fixture, rule_config};
use super::*;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;

#[test]
fn findings_and_options_cover_undeclared_executors_legacy_policy_and_unreadable_sql() {
    crate::tests::install_for_test();
    use no_mistakes_core::codebase::postgres::{SqlFunctionCallFact, UndeclaredExecutorType};
    use no_mistakes_core::codebase::rules::validate_options::collect_config_errors as collect;
    use no_mistakes_core::config::v2::Unanalyzable;

    let mut out = Vec::new();
    let undeclared = vec![
        UndeclaredExecutorType {
            type_name: "Db".into(),
            module: "@example/db".into(),
            line: 2,
            span: (0, 1),
            receiver_name: "db".into(),
            owner: None,
            explicit_annotation: true,
            configured_type: true,
            known_type: false,
        },
        UndeclaredExecutorType {
            type_name: "Pool".into(),
            module: "pg".into(),
            line: 3,
            span: (0, 1),
            receiver_name: "pool".into(),
            owner: None,
            explicit_annotation: true,
            configured_type: false,
            known_type: true,
        },
        UndeclaredExecutorType {
            type_name: String::new(),
            module: String::new(),
            line: 4,
            span: (0, 1),
            receiver_name: "tx".into(),
            owner: None,
            explicit_annotation: false,
            configured_type: false,
            known_type: false,
        },
    ];
    findings::push_undeclared_executors("app.ts", &undeclared, &mut out);
    assert_eq!(out.len(), 3);
    assert!(out[0].message.contains("configured executor receiver"));
    assert!(out[1].message.contains("undeclared executor type"));
    assert!(out[2].message.contains("has no declared executor type"));

    let compiled = CompiledOptions::from_rule(
        &rule_config(serde_json::json!({
            "trustedSqlTags": [{ "module": "@example/sql", "name": "sql" }],
            "helpers": ["lock_row"],
        }))
        .rules[0],
    )
    .unwrap();
    assert!(compiled.scans_executors());
    assert!(!findings::matches_sql_helper(
        &compiled.policy(),
        &SqlFunctionCallFact::new(Vec::new(), 1, 1, None)
    ));

    for (raw, expected) in [
        ("report", Unanalyzable::Report),
        ("fail", Unanalyzable::Report),
        ("advise", Unanalyzable::Advise),
        ("ignore", Unanalyzable::Ignore),
    ] {
        let cfg = rule_config(serde_json::json!({ "unanalyzableSql": raw }));
        assert_eq!(resolve_unanalyzable(&cfg, &cfg.rules[0]).unwrap(), expected);
    }

    let invalid = rule_config(serde_json::json!({
        "helpers": ["  "],
        "unanalyzableSql": "bogus",
    }));
    let mut errors = Vec::new();
    collect(
        Path::new("."),
        None,
        &invalid,
        RULE_ID,
        collect_application_errors,
        &mut errors,
    );
    assert_eq!(errors.len(), 2);

    let root = fixture("error");
    let cfg = rule_config(serde_json::json!({
        "executorNames": [],
        "sqlInclude": ["sql/**/*.sql"],
        "unanalyzable": "report",
    }));
    let missing_findings = check_with_files(&root, &cfg, &[root.join("sql/missing.sql")]).unwrap();
    assert!(missing_findings
        .iter()
        .any(|f| f.message.contains("SQL source could not be read")));
}

#[test]
fn library_functions_that_cannot_apply_or_say_two_things_are_rejected() {
    crate::tests::install_for_test();
    let rows = serde_json::json!({ "name": "rows", "statementArgument": 0 });
    let compile = |options| CompiledOptions::from_rule(&rule_config(options).rules[0]).map(drop);
    assert!(compile(serde_json::json!({
        "importSpecifier": "@example/db",
        "libraryFunctions": [rows, { "name": "lock" }],
    }))
    .is_ok());
    for (options, expected) in [
        (
            serde_json::json!({ "executorNames": ["query"], "libraryFunctions": [rows] }),
            "needs options.importSpecifier",
        ),
        (
            serde_json::json!({
                "importSpecifier": "@example/db",
                "libraryFunctions": [{ "name": " " }],
            }),
            "names must be non-empty",
        ),
        (
            serde_json::json!({
                "importSpecifier": "@example/db",
                "libraryFunctions": [rows, { "name": "rows" }],
            }),
            "lists `rows` twice",
        ),
    ] {
        let error = compile(options).unwrap_err().to_string();
        assert!(error.contains(expected), "{error}");
    }
}

#[test]
fn project_scope_with_schema_catalog_path_loads_and_checks() {
    crate::tests::install_for_test();
    let root = fixture("project-scope");
    let session = AnalysisSession::new(None);
    let config = session
        .config(&root, Some(Path::new(".no-mistakes.yml")))
        .unwrap();
    let files = vec![root.join("sql/locks.sql"), root.join("src/app.ts")];
    let findings = check_with_files(&root, &config, &files).unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].file, "sql/locks.sql");
    assert_eq!(findings[0].line, 4);
}

#[test]
fn ratchet_uses_default_config_path_for_a_programmatically_loaded_rule() {
    crate::tests::install_for_test();
    let root = fixture("ratchet");
    let config: NoMistakesConfig =
        serde_yaml::from_str(&std::fs::read_to_string(root.join("under.yml")).unwrap()).unwrap();
    let source = root.join("sql/check.sql");
    let advisories = no_mistakes_core::codebase::rules::check_with_source_store(
        &root,
        &config,
        &[source],
        |root, config, files, sources| {
            diagnostics_with_files_sources_and_facts(root, config, files, sources, None, false)
                .map(|diagnostics| diagnostics.advisories)
        },
    )
    .unwrap();
    assert!(advisories.iter().any(|finding| {
        finding.file == ".no-mistakes.yml"
            && finding.target.as_deref() == Some("max-unmarked")
            && finding.message.contains("below options.maxUnmarked")
    }));
}
