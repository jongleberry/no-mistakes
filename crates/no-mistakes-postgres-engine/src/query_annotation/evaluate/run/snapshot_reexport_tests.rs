use super::{evaluator, Arc, File, FxHashMap, FxHashSet, Module, PathBuf, RunSnapshot, Value};

#[test]
fn promoted_module_capture_checks_the_forwarded_binding_scope() {
    use crate::{query_annotation, EmbeddedSqlOptions};

    use std::path::Path;

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-require-query-annotation/fixture/reexport-mutation");
    let paths =
        ["leaf.mts", "barrel.mts", "consumer.mts", "mutator.mts"].map(|name| root.join(name));
    let options = EmbeddedSqlOptions::configured("@app/db", &[]);
    let parsed = paths.each_ref().map(|path| {
        let source = std::fs::read_to_string(path).unwrap();
        no_mistakes_ts_facts::ast::with_program(path, &source, |program, source| {
            let mut annotation = query_annotation::collect(program, source, &options);
            annotation.precise_records = true;
            let ts = no_mistakes_ts_facts::extract::extract_import_facts_from_program_with_source(
                program, source,
            );
            (annotation, ts)
        })
        .unwrap()
    });
    let files = FxHashMap::from_iter(paths.iter().zip(&parsed).map(|(path, (annotation, ts))| {
        (
            path.clone(),
            File {
                facts: annotation,
                module: Arc::new(Module::new(Arc::new(ts.clone()))),
                executors: Default::default(),
            },
        )
    }));
    let [leaf, barrel, consumer, mutator] = &paths;
    let mut evaluator = evaluator::new(
        &files,
        |specifier: &str, from: &Path| Some(from.parent()?.join(specifier)),
        false,
    );
    let consumer_id = evaluator.module_ids().id(consumer);
    let leaf_env = evaluator.module_environment(leaf);
    let Value::Array(array_id) = evaluator.scopes[leaf_env]["revisions"] else {
        panic!("leaf owns an exact array binding");
    };
    evaluator.module_environment(barrel);
    let mut snapshot = RunSnapshot::capture(&evaluator);
    let mut unpromotable = FxHashSet::default();
    let initial = evaluator.module_environment(consumer);
    assert!(only_numeric_candidate(
        &evaluator.scopes[initial]["copied"],
        1
    ));
    snapshot.promote_reused(&mut evaluator, &mut unpromotable, 2);
    assert!(snapshot.modules.capture_on_init.contains_key(&consumer_id));

    snapshot.restore(&mut evaluator);
    evaluator.module_environment(mutator);
    assert!(matches!(
        evaluator.argument_objects[&array_id][0],
        Value::Number(2)
    ));
    let updated = evaluator.module_environment(consumer);
    assert!(only_numeric_candidate(
        &evaluator.scopes[updated]["copied"],
        2
    ));
    snapshot.promote_reused(&mut evaluator, &mut unpromotable, 2);
    assert!(!snapshot.modules.contains_key(&consumer_id));

    snapshot.restore(&mut evaluator);
    let fresh = evaluator.module_environment(consumer);
    assert!(only_numeric_candidate(
        &evaluator.scopes[fresh]["copied"],
        1
    ));
}

fn only_numeric_candidate(value: &Value, expected: i64) -> bool {
    match value {
        Value::Number(actual) => *actual == expected,
        Value::Possible(values) | Value::Joined(values) | Value::Aggregate(values) => {
            values.len() == 1 && only_numeric_candidate(&values[0], expected)
        }
        _ => false,
    }
}
