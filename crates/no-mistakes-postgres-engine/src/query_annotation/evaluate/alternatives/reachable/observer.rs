use super::{
    collect_cached, collect_from_roots, collect_warm_from_roots, Arena, ArgumentObjects,
    CapturedBindings, FxHashMap, Prefix, RootSeeds, Scope,
};
#[cfg(any(debug_assertions, feature = "test-instrumentation"))]
#[test]
fn reachability_entrypoints_resolve_observer_once_each() {
    use no_mistakes_rule_kernel::diagnostics::{with_observer, InvocationObserver};

    let current_lookup_count =
        no_mistakes_rule_kernel::diagnostics::context::lookup_counter::current_lookup_count;

    let scopes: [Scope; 0] = [];
    let objects = ArgumentObjects::default();
    let extras = FxHashMap::default();
    let mapped = FxHashMap::default();
    let captured = CapturedBindings::default();
    let arena = Arena {
        objects: &objects,
        extras: &extras,
    };
    for observer in [
        None,
        Some(InvocationObserver::new(false)),
        Some(InvocationObserver::new(true)),
    ] {
        with_observer(observer.clone(), || {
            let before = current_lookup_count();
            collect_from_roots(
                &scopes,
                RootSeeds::default(),
                &[],
                arena,
                &mapped,
                &captured,
            );
            assert_eq!(current_lookup_count() - before, 1, "ordinary walk");

            let before = current_lookup_count();
            collect_warm_from_roots(
                &scopes,
                RootSeeds::default(),
                &[],
                arena,
                &mapped,
                &captured,
            );
            assert_eq!(current_lookup_count() - before, 1, "warm walk");

            let mut prefix = Prefix::default();
            let before = current_lookup_count();
            collect_cached(
                &scopes,
                RootSeeds::default(),
                &[],
                arena,
                &mapped,
                &captured,
                (&mut prefix, 0),
            );
            assert_eq!(current_lookup_count() - before, 1, "cached walk");
        });
        if let Some(observer) = observer {
            let snapshot = observer.snapshot();
            assert_eq!(
                snapshot.work.get("postgres.annotation.reachability_walks"),
                observer.verbose().then_some(&3),
            );
            assert_eq!(
                snapshot.timings.len(),
                if observer.detailed() { 1 } else { 0 }
            );
            if observer.detailed() {
                assert_eq!(
                    snapshot.timings[0].label,
                    "postgres.annotation.reachability_walk"
                );
                assert_eq!(
                    snapshot.timings[0].kind,
                    no_mistakes_rule_kernel::diagnostics::TimingKind::Parallel
                );
            }
        }
    }
}
