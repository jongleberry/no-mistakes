use super::{retain, TransientRoot, Value};

#[test]
fn shared_temporary_containers_keep_each_heap_identity_once() {
    let mut value = Value::Possible(
        vec![
            Value::Arguments(8),
            Value::Prefix("SELECT 1".into(), true, Some(7)),
        ]
        .into(),
    );
    // Distinct paths through shared immutable values must not duplicate roots.
    for _ in 0..12 {
        value = Value::Aggregate(vec![value.clone(), value].into());
    }
    let value = Value::Promise(Box::new(Value::Evaluated(Box::new(value), true)));
    let mut roots = Vec::new();
    retain(&value, &mut roots);
    roots.clear();
    retain(&value, &mut roots);
    assert_eq!(roots.len(), 2);
    assert!(matches!(roots[0], TransientRoot::Argument(8)));
    assert!(matches!(roots[1], TransientRoot::Builder(7)));
}

#[test]
fn scalar_temporary_containers_do_not_allocate_root_entries() {
    let mut value = Value::Possible(
        vec![
            Value::Prefix("SELECT 1".into(), true, None),
            Value::Primitive,
            Value::Unknown,
        ]
        .into(),
    );
    for _ in 0..12 {
        value = Value::Aggregate(vec![value.clone(), value].into());
    }
    let mut roots = Vec::new();
    retain(&value, &mut roots);
    assert_eq!(roots.capacity(), 0);
}

#[test]
fn projection_tracks_copy_on_write_and_in_place_changes() {
    let original = Value::Object(vec![Value::Array(1)].into());
    let mut roots = Vec::new();
    retain(&original, &mut roots);
    let Value::Object(mut changed) = original.clone() else {
        unreachable!()
    };
    assert_eq!(
        changed.projection(|| unreachable!()),
        &[TransientRoot::Argument(1)]
    );
    changed[0] = Value::Arguments(2);
    retain(&Value::Object(changed.clone()), &mut roots);
    changed[0] = Value::Arguments(3);
    retain(&Value::Object(changed), &mut roots);
    retain(&original, &mut roots);
    assert_eq!(roots, [1, 2, 3, 1].map(TransientRoot::Argument));
}
