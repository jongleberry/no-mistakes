use super::{builder, collect, evaluator, id, spec, FxHashMap, FxHashSet, Value};
#[test]
fn nested_cow_and_unique_dense_writes_invalidate_borrowed_summaries() {
    let spec = spec();
    let files = FxHashMap::default();
    let mut e = evaluator(&files, FxHashMap::default());
    let a = id(&spec, "argument");
    e.argument_objects.insert(
        a,
        vec![Value::Aggregate(vec![builder(&spec, "builder")].into())],
    );
    e.argument_objects[&a].references();
    let snapshot = e.argument_objects[&a].clone();
    {
        let slots = e.argument_objects.get_mut(&a).unwrap();
        let Value::Aggregate(values) = &mut slots[0] else {
            unreachable!()
        };
        values.push(builder(&spec, "replacement"));
    }
    assert!(e.argument_objects[&a].cached_references().is_none());
    assert!(!snapshot
        .references()
        .identities
        .contains(&id(&spec, "replacement")));
    let roots = [Value::Arguments(a)];
    let (ids, visits) = collect(&e, &roots);
    assert_eq!(
        ids,
        FxHashSet::from_iter([a, id(&spec, "builder"), id(&spec, "replacement")])
    );
    assert!(visits > 0);
    e.argument_objects[&a].references();
    assert_eq!(collect(&e, &roots).1, 0);
    {
        let slots = e.argument_objects.get_mut(&a).unwrap();
        let Value::Aggregate(values) = &mut slots[0] else {
            unreachable!()
        };
        values.pop();
    }
    assert!(e.argument_objects[&a].cached_references().is_none());
    assert_eq!(
        collect(&e, &roots).0,
        FxHashSet::from_iter([a, id(&spec, "builder")])
    );
}
