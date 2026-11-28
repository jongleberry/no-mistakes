use super::{
    current_observer_with, has_matching_disable_directive_with, EngineHooks, MetricsObserver,
};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

struct CountingObserver {
    verbose: bool,
    total: AtomicU64,
}

impl MetricsObserver for CountingObserver {
    fn increment(&self, _metric: &'static str, amount: u64) {
        self.total.fetch_add(amount, Ordering::SeqCst);
    }

    fn verbose(&self) -> bool {
        self.verbose
    }
}

struct StubHooks {
    observer: Arc<CountingObserver>,
    suppressed: bool,
}

impl EngineHooks for StubHooks {
    fn current_observer(&self) -> Option<Arc<dyn MetricsObserver>> {
        Some(Arc::clone(&self.observer) as Arc<dyn MetricsObserver>)
    }

    fn has_matching_disable_directive(&self, _source: &str, _line: u32, _rule_id: &str) -> bool {
        self.suppressed
    }
}

#[test]
fn unregistered_hooks_default_to_absent_observer_and_unsuppressed() {
    assert!(current_observer_with(None).is_none());
    assert!(!has_matching_disable_directive_with(
        None,
        "// no-mistakes-disable-file r",
        1,
        "r"
    ));
}

#[test]
fn registered_hooks_forward_observer_and_suppression_queries() {
    let observer = Arc::new(CountingObserver {
        verbose: true,
        total: AtomicU64::new(0),
    });
    let hooks = StubHooks {
        observer: Arc::clone(&observer),
        suppressed: true,
    };
    let active = current_observer_with(Some(&hooks)).expect("observer");
    assert!(active.verbose());
    active.increment("postgres.sql.variants_composed", 3);
    assert_eq!(observer.total.load(Ordering::SeqCst), 3);
    assert!(has_matching_disable_directive_with(
        Some(&hooks),
        "code",
        1,
        "postgres-no-offset"
    ));
}
