use super::*;

fn fixture() -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-explain-write-rollback"),
    )
}

#[test]
fn explain_write_rule_direct_entrypoint_respects_sql_scope() {
    let root = fixture().join("fixture/cases");
    let config = crate::config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml")))
        .unwrap();
    let plans = root.join("benchmarks/transactions.sql");
    let findings = check_with_files(
        &root,
        &config,
        &[plans, root.join("other/outside.sql"), root.join(".no-mistakes.yml")],
    )
    .unwrap();
    assert_eq!(findings.len(), 11);
    assert!(findings
        .iter()
        .all(|finding| finding.file == "benchmarks/transactions.sql"));
    assert_eq!(findings[3].target.as_deref(), Some("MERGE"));
}

#[test]
fn explain_write_rule_routes_parse_failures_through_unanalyzable_policy() {
    let base = fixture();
    let root = base.join("fixture/cases");
    let unparsed = root.join("benchmarks/unparsed.sql");
    let files = std::slice::from_ref(&unparsed);
    let sources = Arc::new(crate::codebase::rules::source_store_for_files(files));

    let default_cfg =
        crate::config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
    let advised = diagnostics_with_files_sources_and_facts(
        &root,
        &default_cfg,
        files,
        &sources,
        None,
        false,
    )
    .unwrap();
    assert!(advised.findings.is_empty());
    assert_eq!(advised.advisories.len(), 1);
    assert_eq!(advised.advisories[0].target.as_deref(), Some("unanalyzable"));

    let report_cfg = crate::config::v2::load_v2_config(
        &root,
        Some(&base.join("configs/unanalyzable-report.yml")),
    )
    .unwrap();
    let reported = diagnostics_with_files_sources_and_facts(
        &root,
        &report_cfg,
        files,
        &sources,
        None,
        false,
    )
    .unwrap();
    assert_eq!(reported.findings.len(), 1);
    assert_eq!(reported.findings[0].target.as_deref(), Some("unanalyzable"));
    assert!(reported.advisories.is_empty());

    let ignore_cfg = crate::config::v2::load_v2_config(
        &root,
        Some(&base.join("configs/unanalyzable-ignore.yml")),
    )
    .unwrap();
    let ignored = diagnostics_with_files_sources_and_facts(
        &root,
        &ignore_cfg,
        files,
        &sources,
        None,
        false,
    )
    .unwrap();
    assert!(ignored.findings.is_empty());
    assert!(ignored.advisories.is_empty());

    let mut prefixed = report_cfg;
    prefixed.rules[0].message = Some("custom prefix:".to_owned());
    let with_prefix = diagnostics_with_files_sources_and_facts(
        &root, &prefixed, files, &sources, None, false,
    )
    .unwrap();
    assert!(with_prefix.findings[0].message.starts_with("custom prefix:"));
}

#[test]
fn explain_write_rule_rejects_invalid_sql_scope_options() {
    let fixture = fixture();
    let root = fixture.join("fixture/example");
    let sql_file = root.join("benchmarks/update.sql");
    for name in ["invalid-glob.yml", "invalid-scope-type.yml"] {
        let yaml = std::fs::read_to_string(fixture.join("configs").join(name)).unwrap();
        let config = serde_yaml::from_str(&yaml).unwrap();
        let error = check_with_files(&root, &config, std::slice::from_ref(&sql_file)).unwrap_err();
        assert!(error.to_string().contains("sqlInclude"), "{name}: {error}");
    }
}

#[test]
fn explain_write_rule_keeps_source_read_errors_in_scope() {
    let root = fixture().join("fixture/example");
    let config = crate::config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml")))
        .unwrap();
    let outside = root.join("other/absent.sql");
    assert!(check_with_files(&root, &config, &[outside]).unwrap().is_empty());
    let inside = root.join("benchmarks/absent.sql");
    let error = check_with_files(&root, &config, &[inside]).unwrap_err();
    assert!(error.to_string().contains("failed to collect PostgreSQL facts"), "{error}");
}

#[test]
fn explain_write_rule_validates_rollback_helper_options() {
    let empty_module = Options {
        import_specifier: "@acme/db".into(),
        rollback_helpers: vec![no_mistakes_postgres_rules::explain_write_rollback::RollbackHelperOption {
            module: " ".into(),
            export: "withTx".into(),
            callback_argument: 0,
        }],
        ..Default::default()
    };
    assert!(validate_options(&empty_module).err().unwrap().to_string().contains("non-empty"));

    let dup = Options {
        import_specifier: "@acme/db".into(),
        rollback_helpers: vec![
            no_mistakes_postgres_rules::explain_write_rollback::RollbackHelperOption {
                module: "./src/tx.ts".into(),
                export: "withTx".into(),
                callback_argument: 0,
            },
            no_mistakes_postgres_rules::explain_write_rollback::RollbackHelperOption {
                module: "src/tx.ts".into(),
                export: "withTx".into(),
                callback_argument: 0,
            },
        ],
        ..Default::default()
    };
    assert!(validate_options(&dup).err().unwrap().to_string().contains("more than once"));
}

#[test]
fn explain_write_rule_direct_entrypoint_checks_embedded_ts_fixture() {
    let root = fixture().join("fixture/embedded");
    let config = crate::config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml")))
        .unwrap();
    let files = vec![
        root.join("src/literals.ts"),
        root.join("src/object-arg.ts"),
        root.join("src/quiet.ts"),
        root.join("src/control-flow.ts"),
        root.join("src/helpers.ts"),
        root.join("src/tx-helper.ts"),
    ];
    let findings = check_with_files(&root, &config, &files).unwrap();
    assert!(findings.iter().any(|f| f.file == "src/literals.ts" && f.target.as_deref() == Some("DELETE")));
    assert!(findings.iter().any(|f| f.file == "src/object-arg.ts" && f.target.as_deref() == Some("MERGE")));
    assert!(!findings.iter().any(|f| f.file == "src/quiet.ts"));
}
