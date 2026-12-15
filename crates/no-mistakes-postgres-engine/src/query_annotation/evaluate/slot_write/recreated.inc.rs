#[test]
fn recreated_deleted_slot_callback_runs_only_after_the_arguments_object_escapes() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-require-query-annotation/fixture/helper-tracing-deleted-slot-callback/src/query.mts",
    );
    let source = std::fs::read_to_string(&path).unwrap();
    let options = EmbeddedSqlOptions::configured("@app/db", &[]);
    let facts = no_mistakes_ts_facts::ast::with_program(&path, &source, |program, _| {
        query_annotation::collect(program, &source, &options)
    })
    .unwrap();
    let ts = TsFileFacts::default();
    let files = FxHashMap::from_iter([(
        path.clone(),
        File {
            facts: &facts,
            module: std::sync::Arc::new(Module::new(ts.clone().into())),
            executors: Default::default(),
        },
    )]);
    let mut evaluator = Evaluator {
        files: &files,
        resolve: |_: &str, _: &std::path::Path| -> Option<PathBuf> { None },
        events: Default::default(),
        event_log: Default::default(),
        scopes: Vec::new(),
        modules: Default::default(),
        active_module_initials: Default::default(),
        transient_roots: Default::default(),
        active_callback_functions: Default::default(),
        active_callback_executions: Default::default(),
        untrusted_array_intrinsics: false,
        next_builder: 0,
        builder_tags: Default::default(),
        invalidated_builders: Default::default(),
        exposed_record_identities: Default::default(),
        builder_updates: Default::default(),
        captured_bindings: Default::default(),
        captured_binding_readers: Default::default(),
        mapped_argument_owners: Default::default(),
        mapped_parameter_indices: Default::default(),
        deleted_argument_slots: Default::default(),
        argument_objects: Default::default(),
        argument_extra_slots: Default::default(),
        definite_deleted_argument_slots: Default::default(),
        recreated_argument_slots: Default::default(),
        disconnected_argument_slots: Default::default(),
        fresh_mapped_parameters: Default::default(),
        fresh_mapped_argument_bindings: Default::default(),
        mapped_arguments: Default::default(),
    };
    let root = evaluator.module_environment(&path);
    let call = |name: &str, sql: &str| query_annotation::Expr::Call {
        callee: Box::new(query_annotation::Expr::Name(name.into())),
        args: vec![query_annotation::Expr::Text(sql.into())],
        start: 0,
        end: 0,
    };

    let no_escape = evaluator.expr(
        &call("recreatedCallbackWithoutEscape", "/* no escape */ SELECT 1"),
        &path,
        &root,
        16,
        false,
    );
    assert!(matches!(
        no_escape,
        Value::Prefix(text, true, None) if text == "/* no escape */ SELECT 1"
    ));

    let later_escape = evaluator.expr(
        &call("recreatedCallbackThenEscape", "/* later escape */ SELECT 1"),
        &path,
        &root,
        16,
        false,
    );
    assert!(matches!(later_escape, Value::Unknown));
}

mod formal;
