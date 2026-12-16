#[test]
fn sequential_alternatives_discard_unreachable_builder_taint() {
    let path = crate::test_support::annotation_fixture(
        "helper-tracing-alternative-callback/src/invalidated-state.mts",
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
        evaluator.next_builder >= 32,
        "all disposable builders must be evaluated"
    );
    assert_eq!(evaluator.scopes.len(), 1, "only the module frame survives");
    assert!(evaluator.invalidated_builders.is_empty());
    assert!(evaluator.deleted_argument_slots.is_empty());
    assert!(evaluator.mapped_arguments.is_empty());
}

#[test]
fn nested_scalar_joins_discard_sql_proof_but_keep_callback_references() {
    let path = crate::test_support::annotation_fixture(
        "helper-tracing-live-binding/src/nested-scalars.cjs",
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
    let observer = no_mistakes_rule_kernel::diagnostics::InvocationObserver::new(true);
    let _guard = no_mistakes_rule_kernel::diagnostics::InvocationGuard::install(observer.clone());
    let root = evaluator.module_environment(&path);
    // Restoring the four two-arm alternatives updates only arm-created
    // readers. Their compactions do not change capture ownership either.
    assert!(!observer
        .snapshot()
        .work
        .contains_key("postgres.annotation.captured_reader_rebuilds"));
    for (name, references) in [("scalar", false), ("callback", true)] {
        let original =
            vec![
                FxHashMap::from_iter([("value".into(), evaluator.scopes[root][name].clone())])
                    .into(),
            ];
        let mut joined = original.clone();
        let current =
            vec![FxHashMap::from_iter([("value".into(), super::super::Value::Unknown)]).into()];
        alternatives::bindings::join_with_sql(&mut joined, &current, &original, false);
        if references {
            assert!(matches!(joined[0]["value"], super::super::Value::Joined(_)));
        } else {
            assert!(matches!(joined[0]["value"], super::super::Value::Unknown));
        }
    }
}
