use super::{
    collect_from_roots, saved_function, scalar_tree, Arena, ArgumentObjects, FxHashMap, FxHashSet,
    Reachable, RootSeeds, Scope, TransientRoot, Value,
};
#[test]
fn detached_function_only_container_retains_its_environment() {
    let mut values = super::super::super::super::value::Values::from(vec![scalar_tree()]);
    assert!(!values.contains_reference());
    assert!(!values.contains_environment());
    let scalar_snapshot = values.clone();
    values.push(Value::Promise(Box::new(Value::Evaluated(
        Box::new(Value::Function(
            saved_function(),
            std::path::PathBuf::from("reads.mts").into(),
            42,
        )),
        true,
    ))));

    // Function captures require the environment summary even when the separate
    // builder/argument summary remains empty after a detached mutation.
    assert!(!values.contains_reference());
    let mut reachable = Reachable::default();
    reachable.value(&Value::Object(values));
    assert_eq!(reachable.pending_env, vec![42]);
    assert!(reachable.pending_args.is_empty());
    assert!(reachable.identities.is_empty());
    assert_eq!(reachable.visited_values.len(), 1);

    let mut previous = Reachable::default();
    previous.value(&Value::Object(scalar_snapshot));
    assert_eq!(previous.visited_values.len(), 0);
    assert!(previous.pending_env.is_empty());
}

#[test]
fn transient_roots_keep_private_environments_sparse_slots_and_argument_cycles() {
    let scopes = vec![
        Scope::default(),
        FxHashMap::from_iter([("args".into(), Value::Arguments(8))]).into(),
    ];
    let objects = ArgumentObjects::from_iter([(8, vec![Value::Arguments(8)]), (99, vec![])]);
    let extras = FxHashMap::from_iter([(
        8,
        std::collections::BTreeMap::from_iter([(
            4,
            Value::Prefix("SELECT 1".into(), true, Some(7)),
        )]),
    )]);
    let transient = [
        TransientRoot::Environment(1),
        TransientRoot::Argument(8),
        TransientRoot::Builder(9),
    ];
    let found = collect_from_roots(
        &scopes,
        RootSeeds {
            transient: &transient,
            ..Default::default()
        },
        &[],
        Arena {
            objects: &objects,
            extras: &extras,
        },
        &Default::default(),
        &Default::default(),
    );
    assert_eq!(found.environments, FxHashSet::from_iter([1]));
    assert_eq!(found.arguments, FxHashSet::from_iter([8]));
    assert_eq!(found.identities, FxHashSet::from_iter([7, 8, 9]));
    // Once operand evaluation completes, those otherwise unreachable identities die.
    let released = collect_from_roots(
        &scopes,
        RootSeeds::default(),
        &[],
        Arena {
            objects: &objects,
            extras: &extras,
        },
        &Default::default(),
        &Default::default(),
    );
    assert!(released.environments.is_empty());
    assert!(released.arguments.is_empty());
    assert!(released.identities.is_empty());
}
