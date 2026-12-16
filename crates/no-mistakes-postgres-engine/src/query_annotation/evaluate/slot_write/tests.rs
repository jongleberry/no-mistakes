use super::super::{slot_write, Evaluator, File, Value};
use crate::fx::{fx_map, FxHashMap};
use crate::query_annotation::evaluate::ArgumentObjects;
use crate::query_annotation::modules::Module;
use crate::{extract_embedded_sql_from_program, query_annotation, EmbeddedSqlOptions};
use no_mistakes_ts_facts::extract::ImportFacts as TsFileFacts;
use std::path::PathBuf;

fn test_evaluator<'a>(
    files: &'a FxHashMap<PathBuf, File<'a>>,
) -> Evaluator<'a, fn(&str, &std::path::Path) -> Option<PathBuf>> {
    slot_write::Evaluator {
        files,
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
    }
}

include!("recreated.inc.rs");

fn fixture(name: &str) -> (PathBuf, query_annotation::QueryAnnotationFileFacts) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!(
        "../../test-cases/rules/postgres-require-query-annotation/fixture/helper-tracing-argument-slot-write/src/{name}"
    ));
    let source = std::fs::read_to_string(&path).unwrap();
    let options = EmbeddedSqlOptions::configured("@app/db", &[]);
    let facts = no_mistakes_ts_facts::ast::with_program(&path, &source, |program, _| {
        query_annotation::collect(program, &source, &options)
    })
    .unwrap();
    (path, facts)
}

fn slot_write(facts: &query_annotation::QueryAnnotationFileFacts, name: &str) -> (u32, usize) {
    let Some(query_annotation::Expr::Function(function)) = facts.globals.get(name) else {
        panic!("missing function {name}");
    };
    let Some(index) = function.body.iter().find_map(|step| match step {
        query_annotation::Step::Bind(_, query_annotation::Expr::SlotWrite { index, .. }) => {
            Some(*index)
        }
        _ => None,
    }) else {
        panic!("missing recognized argument slot write in {name}");
    };
    (function.start, index)
}

#[path = "tests/collection.rs"]
mod collection;

#[path = "tests/replacement.rs"]
mod replacement;

#[path = "tests/sparse_aliases.rs"]
mod sparse_aliases;
