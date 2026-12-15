use super::{
    collect_cached, collect_from_roots, collect_warm_from_roots, Arena, CapturedBindings,
    FxHashMap, FxHashSet, Prefix, Reachable, RootSeeds, Scope, TransientRoot, Value,
};
use crate::query_annotation::evaluate::ArgumentObjects;

#[test]
fn shared_containers_are_visited_once_per_reachability_collection() {
    let mut value = Value::Possible(
        vec![
            Value::Prefix("SELECT 1".into(), true, Some(7)),
            Value::Arguments(8),
        ]
        .into(),
    );
    // A shared DAG has exponentially many paths but only thirteen containers.
    for _ in 0..12 {
        value = Value::Aggregate(vec![value.clone(), value].into());
    }
    let mut reachable = Reachable::default();
    reachable.value(&value);
    reachable.value(&value);
    assert_eq!(reachable.visited_values.len(), 13);
    assert_eq!(reachable.identities, FxHashSet::from_iter([7]));
    assert_eq!(reachable.pending_args, vec![8]);
}

fn scalar_tree() -> Value {
    let mut value = Value::Possible(
        vec![
            Value::Prefix("SELECT 1".into(), true, None),
            Value::Primitive,
            Value::Unknown,
            Value::Unsupported,
            Value::SlotDeletion,
        ]
        .into(),
    );
    for _ in 0..12 {
        value = Value::Aggregate(vec![value.clone(), value].into());
    }
    value
}

pub(super) fn saved_function() -> std::sync::Arc<crate::query_annotation::Function> {
    use crate::{query_annotation, EmbeddedSqlOptions};
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-require-query-annotation/fixture/helper-tracing-callback-profile/reads.mts",
    );
    let source = std::fs::read_to_string(&path).unwrap();
    let mut facts = no_mistakes_ts_facts::ast::with_program(&path, &source, |program, _| {
        query_annotation::collect(
            program,
            &source,
            &EmbeddedSqlOptions::configured("@app/db", &[]),
        )
    })
    .unwrap();
    let query_annotation::Expr::Function(function) = facts.globals.remove("profile").unwrap()
    else {
        panic!("saved function summary");
    };
    function
}

#[test]
fn scalar_containers_skip_reachability_walks_even_through_result_wrappers() {
    let scalar = scalar_tree();
    let mut reachable = Reachable::default();
    reachable.value(&scalar);
    assert_eq!(
        reachable.visited_values.len(),
        0,
        "no scalar containers are walked"
    );
    assert!(reachable.pending_env.is_empty());
    assert!(reachable.pending_args.is_empty());
    assert!(reachable.identities.is_empty());

    let wrapped = Value::Promise(Box::new(Value::Evaluated(Box::new(scalar), true)));
    let mut reachable = Reachable::default();
    reachable.value(&wrapped);
    assert_eq!(
        reachable.visited_values.len(),
        0,
        "wrappers do not walk scalar containers"
    );
}

#[test]
fn mixed_containers_keep_environment_argument_and_builder_roots() {
    let mut mixed = Value::Possible(
        vec![
            Value::Function(
                saved_function(),
                std::path::PathBuf::from("reads.mts").into(),
                42,
            ),
            Value::Arguments(8),
            Value::Prefix("SELECT 1".into(), true, Some(7)),
        ]
        .into(),
    );
    mixed = Value::Joined(vec![mixed].into());
    mixed = Value::Object(vec![mixed].into());
    mixed = Value::References(vec![mixed].into());
    mixed = Value::Aggregate(vec![mixed].into());
    mixed = Value::Promise(Box::new(Value::Evaluated(Box::new(mixed), true)));
    let value = Value::Aggregate(vec![scalar_tree(), mixed].into());
    let mut reachable = Reachable::default();
    reachable.value(&value);
    assert_eq!(reachable.pending_env, vec![42]);
    assert_eq!(reachable.pending_args, vec![8]);
    assert_eq!(reachable.identities, FxHashSet::from_iter([7]));
    assert_eq!(
        reachable.visited_values.len(),
        6,
        "the scalar sibling is skipped"
    );
}

mod transient;

mod observer;
