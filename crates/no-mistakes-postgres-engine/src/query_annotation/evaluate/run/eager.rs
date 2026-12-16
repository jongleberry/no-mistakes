use super::run::Evaluator;
use super::{File, FxHashMap, Module, Path};
#[test]
fn missing_prepared_eager_and_runtime_modules_remain_observed_on_cache_hits() {
    use super::super::super::module_cache::source_dependencies::SourceDependencies;
    use crate::query_annotation::{Expr, QueryAnnotationFileFacts};

    let path =
        crate::test_support::annotation_fixture("helper-tracing-source-prerequisites/cached.mts");
    let broken =
        crate::test_support::annotation_fixture("helper-tracing-source-prerequisites/broken.mts");
    let source = std::fs::read_to_string(&path).unwrap();
    let ts = no_mistakes_ts_facts::ast::with_program(&path, &source, |program, source| {
        no_mistakes_ts_facts::extract::extract_import_facts_from_program_with_source(
            program, source,
        )
    })
    .unwrap();
    let failed_source = std::fs::read_to_string(&broken).unwrap();
    assert!(no_mistakes_ts_facts::ast::with_program(&broken, &failed_source, |_, _| ()).is_err());
    let facts = QueryAnnotationFileFacts {
        precise_records: true,
        ..Default::default()
    };
    let files = FxHashMap::from_iter([(
        path.clone(),
        File {
            facts: &facts,
            module: std::sync::Arc::new(Module::new(ts.into())),
            executors: Default::default(),
        },
    )]);
    let mut evaluator = Evaluator {
        files: &files,
        resolve: |specifier: &str, from: &Path| {
            (specifier == "./broken.mjs").then(|| from.with_file_name("broken.mts"))
        },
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
    evaluator.modules.sources =
        SourceDependencies::new(std::sync::Arc::new([broken.clone()].into_iter().collect()));
    let environment = evaluator.module_environment(&path);
    assert_eq!(
        evaluator.modules.sources.failures(),
        [broken.clone()].into_iter().collect()
    );
    assert_eq!(evaluator.module_environment(&path), environment);
    assert_eq!(
        evaluator.modules.sources.failures(),
        [broken.clone()].into_iter().collect()
    );
    evaluator.await_dynamic_import("./broken.mjs", &path);
    assert_eq!(
        evaluator.modules.sources.failures(),
        [broken].into_iter().collect()
    );
    assert!(matches!(
        evaluator.await_expr(
            &Expr::ModuleLoad("./broken.mjs".into()),
            &path,
            &environment,
            16,
            true
        ),
        super::super::super::Value::Unknown
    ));
}
