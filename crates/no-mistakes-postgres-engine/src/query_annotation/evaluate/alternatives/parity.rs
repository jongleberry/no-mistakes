use super::{
    compare, evaluator, query_annotation, File, FxHashMap, Module, Scope, TsFileFacts, Value,
};
#[test]
fn deleted_state_reuses_the_last_walk_and_preserves_every_mutation_table() {
    let (old, new) = compare("deleted-state.cjs");
    assert_eq!(old.1, 0, "verbatim old prune path");
    assert_eq!(
        new.1, 32,
        "all32 saved conditionals hit the proved boundary"
    );
    assert_eq!(
        old.0 - new.0,
        32,
        "remove actual walks, not diagnostic bookkeeping"
    );
}
#[test]
fn opaque_invalidations_retain_the_original_walk_fallback() {
    let (old, new) = compare("invalidated-state.mts");
    assert_eq!(new.1, 0, "opaque mutations invalidate the no-write proof");
    assert_eq!(old.0, new.0);
}
#[test]
fn final_live_guard_keeps_captures_and_moved_transient_environments_conservative() {
    use query_annotation::evaluate::temporaries::TransientRoot;
    // Module initials refer to prepared catalog entries, including in guard tests.
    let path = query_annotation::module_ids::tests::saved_paths().remove(0);
    let facts = Default::default();
    let files = FxHashMap::from_iter([(
        path.clone(),
        File {
            facts: &facts,
            module: std::sync::Arc::new(Module::new(TsFileFacts::default().into())),
            executors: Default::default(),
        },
    )]);
    let mut evaluator = evaluator(&files);
    evaluator.scopes.push(Scope::default());
    let identity = FxHashMap::from_iter([(0, 0)]);
    let moved = FxHashMap::from_iter([(1, 0)]);
    assert!(evaluator.can_reuse_final_live(1, true, true, &identity));
    assert!(!evaluator.can_reuse_final_live(1, false, true, &identity));
    assert!(!evaluator.can_reuse_final_live(1, true, false, &identity));
    assert!(!evaluator.can_reuse_final_live(1, true, true, &moved));
    evaluator.transient_roots = vec![
        TransientRoot::Argument(7),
        TransientRoot::Builder(9),
        TransientRoot::Environment(0),
    ];
    assert!(evaluator.can_reuse_final_live(1, true, true, &identity));
    evaluator
        .transient_roots
        .push(TransientRoot::Environment(1));
    assert!(!evaluator.can_reuse_final_live(1, true, true, &identity));
    evaluator.transient_roots.clear();
    evaluator
        .captured_bindings
        .insert(0, FxHashMap::from_iter([("x".into(), 0)]).into());
    assert!(!evaluator.can_reuse_final_live(1, true, true, &identity));
    evaluator.captured_bindings.clear();
    evaluator.scopes[0].insert("arguments".into(), Value::Arguments(7));
    evaluator.argument_objects.insert(7, vec![Value::Unknown]);
    evaluator.begin_alternative_module_snapshot(0);
    evaluator.record_alternative_module_initial(&path, 0, Default::default());
    assert!(!evaluator.can_reuse_final_live(1, true, true, &identity));
}
