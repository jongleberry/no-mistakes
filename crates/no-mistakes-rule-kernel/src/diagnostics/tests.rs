use super::context::measure_optional;
use super::observer::timing_order;
use super::*;
use std::sync::Arc;
use std::time::Duration;

#[test]
fn disabled_measure_never_reads_the_clock() {
    let (value, duration) = measure_optional(
        None,
        "disabled",
        TimingKind::Serial,
        || panic!("clock was read"),
        || 42,
    );
    assert_eq!(value, 42);
    assert_eq!(duration, Duration::ZERO);
}

#[test]
fn snapshot_sorts_timings_and_work() {
    let observer = InvocationObserver::new(true);
    observer.record_duration("z", Duration::from_millis(2), TimingKind::Parallel);
    observer.record_duration("a", Duration::from_millis(1), TimingKind::Serial);
    observer.increment("source.reads", 2);
    observer.increment("source.reads", 1);
    let snapshot = observer.snapshot();
    assert_eq!(
        snapshot
            .timings
            .iter()
            .map(|entry| entry.label.as_str())
            .collect::<Vec<_>>(),
        vec!["a", "z"]
    );
    assert_eq!(snapshot.work["source.reads"], 3);
}

#[test]
fn stable_timing_order_covers_every_phase_family() {
    let labels = [
        "discovery",
        "discovery.files",
        "read",
        "read.source",
        "parse",
        "parse.source",
        "manifest",
        "manifest.package",
        "resolve",
        "resolve.import",
        "search",
        "ingest",
        "parse+analysis",
        "analysis",
        "prepare",
        "discover.dotnet",
        "discover.vitest",
        "discover.playwright",
        "discover.swift",
        "graph",
        "select.dotnet",
        "select.vitest",
        "select.playwright",
        "select.swift",
        "generic-checks",
        "analysis.react",
        "analysis.queues",
        "analysis.rules",
        "analysis.integration",
        "analysis.codebase",
        "analysis.filesystem_rules",
        "graph.imports",
        "graph.forward_adjacency_normalization",
        "graph.reverse_adjacency_normalization",
        "graph.canonical_flatten",
        "graph.ordinal_construction",
        "graph.playwright_selector_merge",
        "traversal.dependencies",
        "analysis.server",
        "rules.config",
        "playwright.routes",
        "other",
        "output",
    ];
    let observer = InvocationObserver::new(false);
    for label in labels.into_iter().rev() {
        observer.record_duration(label, Duration::ZERO, TimingKind::Serial);
    }
    let snapshot = observer.snapshot();
    assert_eq!(snapshot.timings.len(), labels.len());
    assert_eq!(snapshot.timings.first().unwrap().label, "discovery");
    assert_eq!(snapshot.timings.last().unwrap().label, "output");
}

#[test]
fn concurrent_observers_are_thread_isolated() {
    let first = InvocationObserver::new(true);
    let second = InvocationObserver::new(true);
    let first_thread = std::thread::spawn({
        let observer = Arc::clone(&first);
        move || {
            with_observer(Some(observer), || {
                measure_if_enabled("first", TimingKind::Serial, || ());
            });
        }
    });
    let second_thread = std::thread::spawn({
        let observer = Arc::clone(&second);
        move || {
            with_observer(Some(observer), || {
                measure_if_enabled("second", TimingKind::Serial, || ());
            });
        }
    });
    first_thread.join().unwrap();
    second_thread.join().unwrap();

    assert_eq!(first.snapshot().timings[0].label, "first");
    assert_eq!(second.snapshot().timings[0].label, "second");
}

#[test]
fn with_observer_none_masks_an_inherited_observer() {
    let observer = InvocationObserver::new(true);
    with_observer(Some(Arc::clone(&observer)), || {
        assert!(current().is_some());
        with_observer(None, || {
            assert!(current().is_none());
            measure_if_enabled("masked", TimingKind::Serial, || ());
            let inner = InvocationObserver::new(true);
            with_observer(Some(Arc::clone(&inner)), || {
                assert!(current().is_some());
                measure_if_enabled("inner", TimingKind::Serial, || ());
            });
            assert!(current().is_none());
            assert_eq!(inner.snapshot().timings[0].label, "inner");
        });
        assert!(current().is_some());
    });
    assert!(observer.snapshot().timings.is_empty());
}

#[test]
fn with_observer_resets_inherited_parallel_timing() {
    with_timing_kind(TimingKind::Parallel, || {
        assert_eq!(current_timing_kind(), TimingKind::Parallel);
        with_observer(None, || {
            assert_eq!(current_timing_kind(), TimingKind::Serial);
        });
        with_observer(Some(InvocationObserver::new(false)), || {
            assert_eq!(current_timing_kind(), TimingKind::Serial);
        });
        assert_eq!(current_timing_kind(), TimingKind::Parallel);
    });
}

#[test]
fn timing_order_preserves_every_exact_rank() {
    let expected = [
        ("check.prepare", 5),
        ("discovery", 10),
        ("read", 20),
        ("parse", 30),
        ("manifest", 40),
        ("resolve", 50),
        ("search", 60),
        ("ingest", 61),
        ("parse+analysis", 62),
        ("analysis", 63),
        ("prepare", 100),
        ("discover.dotnet", 110),
        ("discover.vitest", 111),
        ("discover.playwright", 112),
        ("discover.swift", 113),
        ("graph", 120),
        ("select.dotnet", 130),
        ("select.vitest", 131),
        ("select.playwright", 132),
        ("select.swift", 133),
        ("generic-checks", 140),
        ("analysis.react", 200),
        ("analysis.queues", 201),
        ("analysis.rules", 202),
        ("analysis.integration", 203),
        ("analysis.codebase", 204),
        ("analysis.filesystem_rules", 205),
        ("output", 900),
    ];

    for (label, rank) in expected {
        assert_eq!(timing_order(label), rank, "{label}");
    }
}

#[test]
fn timing_order_preserves_every_prefix_fallback_rank() {
    let expected = [
        ("check.prepare.catalog", 6),
        ("discovery.files", 11),
        ("read.source", 21),
        ("parse.source", 31),
        ("manifest.package", 41),
        ("resolve.import", 51),
        ("graph.imports", 301),
        ("traversal.dependencies", 400),
        ("analysis.server", 500),
        ("rules.config", 600),
        ("playwright.routes", 700),
    ];

    for (label, rank) in expected {
        assert_eq!(timing_order(label), rank, "{label}");
    }
}

#[test]
fn timing_order_uses_unknown_fallback_rank() {
    for label in ["", "other", "discover.unknown"] {
        assert_eq!(timing_order(label), 800, "{label}");
    }
}

#[test]
fn timing_order_prefers_exact_rank_over_matching_prefix() {
    assert_eq!(timing_order("analysis.react"), 200);
    assert_eq!(timing_order("analysis.react.child"), 500);
}

#[test]
fn record_ast_walk_increments_only_when_an_observer_is_installed() {
    record_ast_walk();
    let observer = InvocationObserver::new(true);
    let guard = InvocationGuard::install(observer.clone());
    record_ast_walk();
    record_ast_walk();
    drop(guard);
    assert_eq!(observer.snapshot().work["ast.walks"], 2);
}

#[test]
fn concurrent_work_and_source_counts_preserve_exact_totals() {
    let observer = InvocationObserver::new(true);
    let other = InvocationObserver::new(true);
    std::thread::scope(|scope| {
        for worker in 0..8 {
            let observer = &observer;
            let other = &other;
            scope.spawn(move || {
                let own_path = std::path::PathBuf::from(format!("worker-{worker}.ts"));
                with_observer(Some(Arc::clone(observer)), || {
                    for _ in 0..1_000 {
                        // Start with missing keys to exercise concurrent insertion
                        // as well as the established counter fast path.
                        current().unwrap().increment("shared", 3);
                        observer.increment("parse.requests", 1);
                        observer.increment("resolver.computations", 2);
                        observer.increment("source.bytes", 0);
                        observer.increment("extension.zero", 0);
                        observer.record_source_read(std::path::Path::new("shared.ts"));
                        observer.record_source_read(&own_path);
                        with_observer(Some(Arc::clone(other)), || {
                            current().unwrap().increment("nested", 2);
                        });
                    }
                });
            });
        }
    });
    assert_eq!(
        observer.snapshot().work,
        std::collections::BTreeMap::from([
            ("extension.zero", 0),
            ("parse.requests", 8_000),
            ("resolver.computations", 16_000),
            ("shared", 24_000),
            ("source.bytes", 0),
        ])
    );
    assert_eq!(
        other.snapshot().work,
        std::collections::BTreeMap::from([("nested", 16_000)])
    );
    let reads = observer.source_read_snapshot();
    assert_eq!(reads.len(), 9);
    assert_eq!(reads[std::path::Path::new("shared.ts")], 8_000);
    for worker in 0..8 {
        assert_eq!(
            reads[&std::path::PathBuf::from(format!("worker-{worker}.ts"))],
            1_000
        );
    }
    let basic = InvocationObserver::new(false);
    basic.record_source_read(std::path::Path::new("ignored.ts"));
    assert!(basic.source_read_snapshot().is_empty());
}

#[test]
fn rule_timings_follow_their_phase_and_sort_slowest_first() {
    let observer = InvocationObserver::new(false);
    for (label, ms) in [
        ("analysis.filesystem_rules.z", 1),
        ("analysis.rules.b", 3),
        ("analysis.rules.a", 3),
        ("analysis.rules.slow", 5),
        ("analysis.rules", 10),
        ("analysis.filesystem_rules", 8),
        ("analysis.filesystem_rules.slow", 4),
    ] {
        observer.record_duration(label, Duration::from_millis(ms), TimingKind::Parallel);
    }
    let labels: Vec<_> = observer
        .snapshot()
        .timings
        .into_iter()
        .map(|t| t.label)
        .collect();
    assert_eq!(
        labels,
        [
            "analysis.rules",
            "analysis.rules.slow",
            "analysis.rules.a",
            "analysis.rules.b",
            "analysis.filesystem_rules",
            "analysis.filesystem_rules.slow",
            "analysis.filesystem_rules.z",
        ]
    );
}

#[test]
fn trace_source_read_is_verbose_only_and_accumulates_across_threads() {
    let basic = InvocationObserver::new(false);
    basic.trace_source_read(|| std::thread::sleep(Duration::from_millis(1)));
    assert!(basic.snapshot().timings.is_empty());

    let verbose_unused = InvocationObserver::new(true);
    assert!(verbose_unused.snapshot().timings.is_empty());

    let verbose = InvocationObserver::new(true);
    std::thread::scope(|scope| {
        for _ in 0..4 {
            let observer = Arc::clone(&verbose);
            scope.spawn(move || {
                observer.trace_source_read(|| std::thread::sleep(Duration::from_millis(2)));
            });
        }
    });
    let timings = verbose.snapshot().timings;
    assert_eq!(timings.len(), 1);
    assert_eq!(timings[0].label, "read.source");
    assert_eq!(timings[0].kind, TimingKind::Parallel);
    assert!(timings[0].duration >= Duration::from_millis(2));
}

#[test]
fn timing_order_ranks_tests_plan_phases_in_execution_order() {
    let exact = [
        ("tests_plan.inventory", 70),
        ("tests_plan.dependencies", 71),
        ("tests_plan.resolver", 72),
        ("tests_plan.test_projects", 73),
        ("tests_plan.discovery", 74),
        ("tests_plan.facts", 75),
        ("tests_plan.graph_build", 76),
        ("tests_plan.graph_and_discovery", 76),
        ("tests_plan.fallback", 77),
        ("tests_plan.select", 78),
        ("tests_plan.assemble", 79),
        ("tests_plan.render", 80),
    ];
    for (label, rank) in exact {
        assert_eq!(timing_order(label), rank, "{label}");
    }
    assert_eq!(timing_order("tests_plan.other"), 81);
}
