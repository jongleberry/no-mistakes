#[test]
fn sequential_alternatives_discard_unreachable_deleted_slots() {
    let path = crate::test_support::annotation_fixture(
        "helper-tracing-alternative-callback/src/deleted-state.cjs",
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
    let mut evaluator = test_evaluator(&files);
    let root = evaluator.module_environment(&path);
    assert_eq!(root, 0);
    assert!(
        evaluator.next_builder >= 64,
        "both helper arms must execute"
    );
    assert_eq!(evaluator.scopes.len(), 1, "only the module frame survives");
    assert!(evaluator.deleted_argument_slots.is_empty());
    assert!(evaluator.mapped_arguments.is_empty());
}
#[test]
fn retained_mapping_preserves_deleted_slots_after_alias_rebinding() {
    let path = crate::test_support::annotation_fixture(
        "helper-tracing-alternative-callback/src/disconnected-metadata.cjs",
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
    let mut evaluator = test_evaluator(&files);
    let root = evaluator.module_environment(&path);
    assert!(matches!(
        evaluator.scopes[root].get("result"),
        Some(super::super::Value::Prefix(text, true, None))
            if text == "/* disconnected parameter */ SELECT 1"
    ));
}
