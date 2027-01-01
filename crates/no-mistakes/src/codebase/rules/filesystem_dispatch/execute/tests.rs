use super::*;
use crate::codebase::ts_source::{FileInventory, SourceStore};
use crate::diagnostics::{InvocationObserver, TimingKind};
use std::sync::Arc;

#[test]
fn trace_rule_records_enabled_observers() {
    let verbose = InvocationObserver::new(true);
    let sources = SourceStore::new_observed(
        Arc::new(FileInventory::from_paths(&[])),
        Some(verbose.clone()),
    );
    assert_eq!(
        trace_rule(&sources, "special", || {
            let current = crate::diagnostics::current().expect("rule observer must be installed");
            assert!(Arc::ptr_eq(&current, &verbose));
            current.increment("test.rule.work", 1);
            42
        }),
        42
    );
    assert_eq!(verbose.snapshot().work["test.rule.work"], 1);
    let timings = verbose.snapshot().timings;
    assert_eq!(timings.len(), 1);
    assert_eq!(timings[0].label, "analysis.filesystem_rules.special");
    assert_eq!(timings[0].kind, TimingKind::Parallel);

    let sources = SourceStore::new_observed(Arc::new(FileInventory::from_paths(&[])), None);
    assert_eq!(trace_rule(&sources, "untimed", || 7), 7);
}
