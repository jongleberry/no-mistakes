use crate::CheckFactMapPostgresExt as _;
use crate::CheckFileFactsPostgresExt as _;
#[test]
fn verdict_recording_errors_when_embedded_path_has_no_statement_facts() {
    let root = fixture("fail");
    let listed = root.join("src/listed.ts");
    let embedded_path = root.join("src/embedded.ts");
    let config: NoMistakesConfig = serde_yaml::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-generated-column-predicates/configs/extra-invoices.yml"
    )))
    .unwrap();
    let opts = compile_options(&config.rules[0].try_rule_options().unwrap()).unwrap();
    let mut facts = no_mistakes_core::codebase::check_facts::CheckFactMap::default();
    facts.enable_sql_verdicts();
    let mut file = no_mistakes_core::codebase::check_facts::CheckFileFacts::default();
    file.postgres_mut().embedded_sql.push((
        std::sync::Arc::new(opts.embedded.clone()),
        crate::postgres::EmbeddedSqlFileFacts {
            forwarded_sql_slots: Default::default(),
            sql_outputs: None,
            lock_helper_summaries: Default::default(),
            imported_lock_helpers: Default::default(),
            inventory_helpers: Default::default(),
            inventory_helper_invocations: Default::default(),
            inventory_helper_calls: Default::default(),
            transaction_callbacks: Default::default(),
            path: embedded_path.clone(),
            executor_bindings: Vec::new(),
            calls: Vec::new(),
            call_spans: Vec::new(),
            exported_helpers: Default::default(),
            exported_constants: Default::default(),
            exported_const_records: Default::default(),
            imported_record_escapes: Vec::new(),
            static_fragments: Default::default(),
            exported_programs: Default::default(),
            silent_functions: Default::default(),
        function_return_fragments: Default::default(),
            pending_imported: Vec::new(),
            imported_call_lines: Default::default(),
            source_comment_spans: Vec::new(),
            rust: None,
            rust_sql_executions: Vec::new(),
            fragments: Vec::new(),
            fragment_sites: Vec::new(),
            fragment_variants: Vec::new(),
            call_fragments: Default::default(),
            runtime_loop_appends: Vec::new(),
            param_append_fragments: Vec::new(),
            matched_factory_names: Vec::new(),
            matched_type_names: Vec::new(),
            pending_relative: Default::default(),
            undeclared_executor_types: Vec::new(),
            unproven_member_queries: Vec::new(),
            postgres_rule_ids: Vec::new(),
            record_unproven_spans: true,
            object_queries: Default::default(),
            query_starts: Default::default(),
            ratchet_unproven: None,
            explain_write_rollback: Vec::new(),
            composed_builders: Vec::new(),
            unread_executor_lines: Vec::new(),
        }
        .into(),
    ));
    facts.ts.insert(listed.clone(), std::sync::Arc::new(file));
    facts.postgres_mut().embedded.insert(
        &listed,
        &opts.embedded,
        Ok(std::sync::Arc::new(Vec::new())),
    );
    let sources = super::super::source_store_for_files(std::slice::from_ref(&listed));
    let error = scan::scan(
        &root,
        &opts,
        std::slice::from_ref(&listed),
        std::slice::from_ref(&embedded_path),
        &sources,
        &facts,
        &no_mistakes_core::codebase::rules::config_diagnostic::ConfigAnchor::fallback(),
    )
    .expect_err("statement facts");
    assert!(
        error
            .to_string()
            .contains("prepared PostgreSQL facts are missing"),
        "{error}"
    );
}

#[test]
fn advising_applications_leave_advisories_unstamped_without_verdict_sink() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check/postgres-query-groups/advisories");
    let mut config: NoMistakesConfig = serde_yaml::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/check/postgres-query-groups/advisories/generated-predicates.yml"
    )))
    .unwrap();
    config.materialize_analysis_defaults().unwrap();
    let paths = [root.join("schema.sql"), root.join("predicates.sql")];
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&paths);
    let facts = crate::postgres::prepare_rule_sql_facts(
        &root,
        &paths,
        sources.clone(),
        &config,
        &[RULE_ID],
    )
    .unwrap();
    let findings =
        check_with_files_sources_and_facts(&root, &config, &paths, &sources, &facts).unwrap();
    assert!(findings.is_empty(), "{findings:?}");
    let verdicts = facts.sql_verdicts();
    assert_eq!(verdicts.len(), 2, "{verdicts:?}");
    assert!(verdicts
        .iter()
        .all(|verdict| verdict.advisory && verdict.application.is_none()));
}
