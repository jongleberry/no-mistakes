use crate::codebase::check_facts::CheckFactMap;

pub(super) fn counts(run: impl FnOnce() -> Vec<CheckFactMap>) -> (Vec<CheckFactMap>, u64) {
    let observer = crate::diagnostics::InvocationObserver::new(true);
    let maps = crate::diagnostics::with_observer(Some(observer.clone()), run);
    let count = observer
        .snapshot()
        .work
        .get("postgres.embedded.collections")
        .copied()
        .unwrap_or(0);
    (maps, count)
}

pub(super) fn assert_embedded_collections(actual: u64, expected: u64, context: &str) {
    #[cfg(feature = "test-instrumentation")]
    assert_eq!(actual, expected, "{context}");
    #[cfg(not(feature = "test-instrumentation"))]
    {
        let _ = expected;
        assert_eq!(actual, 0, "{context}");
    }
}

pub(super) fn assert_embedded_collections_opt(actual: Option<u64>, expected: u64, context: &str) {
    #[cfg(feature = "test-instrumentation")]
    assert_eq!(actual, Some(expected), "{context}");
    #[cfg(not(feature = "test-instrumentation"))]
    {
        let _ = expected;
        assert_eq!(actual, None, "{context}");
    }
}
