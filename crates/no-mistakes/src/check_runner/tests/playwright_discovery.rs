use super::run_all;
use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn check_without_playwright_rules_discovers_once() {
    // Equal findings still pass if Playwright walks the repo again. The
    // session records that single discovery on these counters.
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check-runner/empty");
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let results = {
        let _guard = no_mistakes::diagnostics::InvocationGuard::install(Arc::clone(&observer));
        run_all(root, None, None).unwrap()
    };

    assert!(results.rules.is_empty(), "{:?}", results.rules);
    let work = observer.snapshot().work;
    assert_eq!(
        work.get("discovery.requests").copied(),
        Some(1),
        "{work:#?}"
    );
    assert_eq!(
        work.get("discovery.cache_hits").copied().unwrap_or(0),
        0,
        "{work:#?}"
    );
    assert_eq!(work.get("discovery.roots").copied(), Some(1), "{work:#?}");
}
