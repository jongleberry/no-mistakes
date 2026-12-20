#![cfg_attr(
    unix,
    expect(
        clippy::disallowed_methods,
        reason = "Resource timing tests require a real monotonic clock."
    )
)]
use super::resources_usage;
use super::{InvocationObserver, TimingKind};

#[test]
fn basic_and_disabled_diagnostics_add_no_resource_calls() {
    let count = resources_usage::tests::sample_count();
    no_mistakes_rule_kernel::diagnostics::context::measure_optional(
        None,
        "disabled",
        TimingKind::Serial,
        || panic!("disabled clock"),
        || (),
    );
    let observer = InvocationObserver::new(false);
    observer.trace("basic", TimingKind::Serial, || ());
    assert!(observer.verbose_snapshot().is_none());
    assert_eq!(resources_usage::tests::sample_count(), count);
}

#[test]
#[cfg(unix)]
fn dispatch_is_transparent_and_nested_and_parallel_spans_do_not_sample() {
    let observer = InvocationObserver::new(true);
    let count = resources_usage::tests::sample_count();
    observer.trace("invocation.dispatch", TimingKind::Serial, || {
        observer.trace("phase", TimingKind::Serial, || {
            observer.trace("nested", TimingKind::Serial, || ());
            observer.trace("worker", TimingKind::Parallel, || {
                observer.trace("worker.child", TimingKind::Serial, || ());
            });
        });
        observer.trace("parallel", TimingKind::Parallel, || {
            observer.trace("parallel.child", TimingKind::Serial, || ());
        });
    });
    assert_eq!(resources_usage::tests::sample_count() - count, 2);
    let phases = observer.verbose_snapshot().unwrap().phases;
    assert_eq!(phases.len(), 1);
    assert_eq!(phases[0].label, "phase");
}

#[test]
#[cfg(unix)]
fn phase_wall_interval_includes_both_resource_samples() {
    let observer = InvocationObserver::new(true);
    let before = resources_usage::tests::sample_count();
    let samples_at_clock = std::cell::RefCell::new(Vec::new());
    no_mistakes_rule_kernel::diagnostics::context::measure_optional(
        Some(&observer),
        "phase",
        TimingKind::Serial,
        || {
            samples_at_clock
                .borrow_mut()
                .push(resources_usage::tests::sample_count());
            std::time::Instant::now()
        },
        || (),
    );
    assert_eq!(*samples_at_clock.borrow(), [before, before + 2]);
}

#[test]
#[cfg(unix)]
fn facts_preparation_is_transparent_to_syntax_and_projection_resources() {
    let observer = InvocationObserver::new(true);
    let count = resources_usage::tests::sample_count();
    observer.trace("facts.prepare", TimingKind::Serial, || {
        for _ in 0..2 {
            observer.trace("parse", TimingKind::Serial, || ());
            observer.trace("postgres.annotation.project", TimingKind::Serial, || ());
        }
    });
    assert_eq!(resources_usage::tests::sample_count() - count, 8);
    let phases = observer.verbose_snapshot().unwrap().phases;
    assert_eq!(phases.len(), 2);
    assert_eq!(phases[0].label, "parse");
    assert_eq!(phases[1].label, "postgres.annotation.project");
}

#[test]
#[cfg(unix)]
fn overlapping_independent_serial_siblings_omit_both_resource_records() {
    let observer = InvocationObserver::new(true);
    let barrier = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            observer.trace("first", TimingKind::Serial, || {
                barrier.wait();
                barrier.wait();
            });
        });
        barrier.wait();
        observer.trace("second", TimingKind::Serial, || {
            barrier.wait();
        });
    });
    assert!(observer.verbose_snapshot().unwrap().phases.is_empty());
    assert_eq!(observer.snapshot().timings.len(), 2);
    observer.trace("after", TimingKind::Serial, || ());
    assert_eq!(
        observer.verbose_snapshot().unwrap().phases[0].label,
        "after"
    );
}

#[test]
#[cfg(unix)]
fn serial_envelope_keeps_parallel_workers_and_their_serial_children() {
    let observer = InvocationObserver::new(true);
    observer.trace("envelope", TimingKind::Serial, || {
        let barrier = std::sync::Barrier::new(2);
        std::thread::scope(|scope| {
            for _ in 0..2 {
                let observer = &observer;
                let barrier = &barrier;
                scope.spawn(move || {
                    observer.trace("worker", TimingKind::Parallel, || {
                        barrier.wait();
                        observer.trace("child", TimingKind::Serial, || ());
                    });
                });
            }
        });
    });
    let phases = observer.verbose_snapshot().unwrap().phases;
    assert_eq!(phases.len(), 1);
    assert_eq!(phases[0].label, "envelope");
}
