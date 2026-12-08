use super::super::{Evaluator, File, Value};
use super::*;
use crate::codebase::postgres::query_annotation::module_ids::tests::{saved_paths, HashBytes};
use crate::codebase::postgres::query_annotation::modules::Module;
use crate::codebase::postgres::{
    extract_embedded_sql_from_program, query_annotation, EmbeddedSqlOptions,
};
use crate::codebase::ts_source::facts::{
    collect_file_facts_from_program, TsFactContext, TsFactPlan,
};
use crate::fx::FxHashMap;
use std::hash::Hash;
use std::path::PathBuf;

#[test]
fn actual_snapshot_cache_keys_hash_no_path_bytes_and_retain_shared_identities() {
    let paths = saved_paths();
    let ids = Arc::new(ModuleIds::new(paths.clone()));
    let mut cache = ModuleCache::with_ids(Arc::clone(&ids));
    for (frame, path) in paths.iter().enumerate() {
        cache.insert(ids.id(path), frame);
    }
    let snapshot = cache.clone();
    assert!(Arc::ptr_eq(
        cache.ids.get().unwrap(),
        snapshot.ids.get().unwrap()
    ));
    let mut work = HashBytes::default();
    for key in cache.keys() {
        key.hash(&mut work);
    }
    assert_eq!(work.0, paths.len() * std::mem::size_of::<usize>());
    // Frame compaction changes frame values, never the immutable module key.
    for frame in cache.values_mut() {
        *frame += 7;
    }
    for (frame, path) in paths.iter().enumerate() {
        assert_eq!(cache[&ids.id(path)], frame + 7);
    }
    cache.clone_from(&snapshot);
    for (frame, path) in paths.iter().enumerate() {
        assert_eq!(cache[&ids.id(path)], frame);
    }
    assert!(Arc::ptr_eq(cache.ids.get().unwrap(), &ids));
}

#[test]
fn failure_sidecars_do_not_change_semantic_cache_equality() {
    let paths = saved_paths();
    let ids = Arc::new(ModuleIds::new(paths.clone()));
    let mut cache = ModuleCache::with_ids(ids);
    let snapshot = cache.clone();
    cache.sources = source_dependencies::SourceDependencies::new(Arc::new(
        [paths[0].clone()].into_iter().collect(),
    ));
    cache.sources.consult(&paths[0]);
    assert!(cache == snapshot);
    assert_eq!(cache.sources.failures().len(), 1);
    assert!(snapshot.sources.failures().is_empty());
}

fn module_record_exposure_values(name: &str) -> Vec<Value> {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/rules/postgres-require-query-annotation/fixture/helper-tracing-module-record-exposure/src");
    let path = base.join(name);
    let options_path = base.join("options.mts");
    let configure = base.join("configure.mts");
    let options = EmbeddedSqlOptions::configured("@app/db", &[]);
    let prepared = [&path, &options_path, &configure]
        .into_iter()
        .map(|path| {
            let source = std::fs::read_to_string(path).unwrap();
            let (mut facts, embedded, ts) =
                crate::ast::with_program(path, &source, |program, _| {
                    (
                        query_annotation::collect(program, &source, &options),
                        extract_embedded_sql_from_program(path, program, &source, &options),
                        collect_file_facts_from_program(
                            path,
                            TsFactPlan {
                                imports: true,
                                module_bindings: true,
                                ..Default::default()
                            },
                            &TsFactContext::default(),
                            &source,
                            program,
                            None,
                            None,
                        ),
                    )
                })
                .unwrap();
            facts.precise_records = true;
            (path.clone(), (facts, embedded, ts))
        })
        .collect::<Vec<_>>();
    let files = prepared
        .iter()
        .map(|(path, (facts, embedded, ts))| {
            (
                path.clone(),
                File {
                    facts,
                    module: std::sync::Arc::new(Module::new(ts.clone().into())),
                    executors: embedded.call_spans.iter().copied().collect(),
                },
            )
        })
        .collect::<FxHashMap<_, _>>();
    let mut evaluator = Evaluator {
        files: &files,
        resolve: |specifier: &str, _: &std::path::Path| -> Option<PathBuf> {
            match specifier {
                "./options.mjs" => Some(options_path.clone()),
                "./configure.mjs" => Some(configure.clone()),
                _ => None,
            }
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
    evaluator.module_environment(&path);
    let (_, (_, embedded, _)) = prepared
        .iter()
        .find(|(prepared, _)| prepared == &path)
        .unwrap();
    embedded
        .call_spans
        .iter()
        .flat_map(|span| {
            evaluator
                .events
                .get(&(path.clone(), *span))
                .into_iter()
                .flatten()
                .map(|(_, value)| value.clone())
                .collect::<Vec<_>>()
        })
        .collect()
}

fn value_shape(value: &Value) -> String {
    match value {
        Value::Prefix(text, precise, _) => format!("prefix:{text}:{precise}"),
        Value::Unknown => "unknown".into(),
        Value::Aggregate(values) => format!(
            "aggregate[{}]",
            values.iter().map(value_shape).collect::<Vec<_>>().join(",")
        ),
        Value::Object(values) => format!(
            "object[{}]",
            values.iter().map(value_shape).collect::<Vec<_>>().join(",")
        ),
        Value::Record(values, _) => format!(
            "record[{}]",
            values.iter().map(value_shape).collect::<Vec<_>>().join(",")
        ),
        Value::Joined(values) => format!(
            "joined[{}]",
            values.iter().map(value_shape).collect::<Vec<_>>().join(",")
        ),
        Value::Possible(values) => format!(
            "possible[{}]",
            values.iter().map(value_shape).collect::<Vec<_>>().join(",")
        ),
        Value::Promise(value) | Value::Evaluated(value, _) => {
            format!("wrapped({})", value_shape(value))
        }
        other => format!("other:{:?}", std::mem::discriminant(other)),
    }
}

#[test]
fn reused_module_initializers_replay_record_exposure_in_each_alternative() {
    let values = module_record_exposure_values("query.mts");
    assert!(
        values
            .iter()
            .all(|value| !matches!(value, Value::Prefix(text, true, None) if text == "SELECT 1")),
        "the reused initializer's opaque exposure must not prove the imported record SQL: {}",
        values.iter().map(value_shape).collect::<Vec<_>>().join(";")
    );
    assert!(
        values
            .iter()
            .any(|value| matches!(value, Value::Aggregate(_) | Value::Unknown)),
        "the exposed record falls back to an unproven object read: {}",
        values.iter().map(value_shape).collect::<Vec<_>>().join(";")
    );

    let control = module_record_exposure_values("query-control.mts");
    assert!(
        control
            .iter()
            .any(|value| matches!(value, Value::Prefix(text, true, None) if text == "SELECT 1")),
        "an arm that does not load the module keeps the original record SQL"
    );
}
