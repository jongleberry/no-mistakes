mod invocation_policy;
#[cfg(unix)]
mod progress_invocation;

use super::*;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

#[test]
fn observer_modes_installation_and_legacy_adapter_are_covered() {
    assert!(DiagnosticsArgs::default().observer().is_none());
    assert!(DiagnosticsArgs::default().progress_interval().is_none());
    let progress = DiagnosticsArgs {
        progress: true,
        progress_interval: 5,
        ..DiagnosticsArgs::default()
    };
    assert_eq!(progress.progress_interval(), Some(Duration::from_millis(5)));
    assert!(progress.observer().unwrap().progress_enabled());
    assert!(DiagnosticsArgs {
        timings: true,
        verbose_timings: false,
        ..DiagnosticsArgs::default()
    }
    .observer()
    .is_some());
    let verbose = DiagnosticsArgs {
        timings: false,
        verbose_timings: true,
        ..DiagnosticsArgs::default()
    }
    .observer()
    .expect("verbose timings imply an observer");
    assert!(verbose.verbose());

    let guard = InvocationGuard::install(verbose.clone());
    assert!(Arc::ptr_eq(
        &current().expect("observer installed"),
        &verbose
    ));
    assert_eq!(verbose.trace("trace", TimingKind::Serial, || 7), 7);
    let (value, _) = verbose.measure("measure", TimingKind::Parallel, || 8);
    assert_eq!(value, 8);
    let (value, _) = measure_if_enabled("current", TimingKind::Serial, || 9);
    assert_eq!(value, 9);
    let nested = LegacyDiagnosticsGuard::new(true, true);
    assert!(nested.observer.is_none());
    drop(nested);
    verbose.render_stderr();
    drop(guard);

    let basic = InvocationObserver::new(false);
    basic.increment("ignored", 1);
    assert!(basic.snapshot().work.is_empty());
    basic.render_stderr();

    let disabled_legacy = LegacyDiagnosticsGuard::new(false, false);
    assert!(disabled_legacy.observer.is_none());
}

#[test]
fn nested_timings_inherit_parallel_context() {
    let observer = InvocationObserver::new(true);
    with_observer(Some(Arc::clone(&observer)), || {
        measure_if_enabled("outer", TimingKind::Parallel, || {
            crate::perf_trace::trace("inner", || ());
        });
    });
    assert!(observer
        .snapshot()
        .timings
        .iter()
        .all(|timing| timing.kind == TimingKind::Parallel));
}

#[test]
fn invocation_hooks_bridge_observer_stderr_and_timeout_renderers() {
    let observer = InvocationObserver::with_progress(false, true);
    let _guard = InvocationGuard::install(Arc::clone(&observer));
    let hooked = no_mistakes_invocation::hooks::current_observer().expect("registered observer");
    assert!(hooked.progress_enabled());
    hooked.render_progress_signal_stderr();
    no_mistakes_invocation::hooks::print_stderr(format_args!("hooked stderr message"));
    no_mistakes_invocation::hooks::render_timeout_stderr(
        Some(hooked),
        "hooked timeout".to_string(),
    );
    no_mistakes_invocation::hooks::render_timeout_stderr(None, "hooked plain timeout".to_string());
}

#[test]
fn verbose_reports_preserve_platform_resource_and_memory_fields() {
    let observer = InvocationObserver::new(true);
    observer.record_duration("parallel", Duration::from_millis(3), TimingKind::Parallel);
    observer.increment("source.bytes", 12);
    observer.trace("phase", TimingKind::Serial, || {
        observer.trace_file(
            DiagnosticFilePass::ValueFlowFinalize,
            Path::new("source.ts"),
            12,
            || (),
        );
    });
    let snapshot = observer.verbose_snapshot().unwrap();
    let json = serde_json::to_value(&snapshot).unwrap();
    #[cfg(unix)]
    {
        assert_eq!(json["phases"][0]["label"], "phase");
        for field in [
            "wallMs",
            "userMs",
            "systemMs",
            "utilization",
            "peakRssKiB",
            "peakRssDeltaKiB",
        ] {
            assert!(json["phases"][0][field].is_number(), "{field}: {json}");
        }
        assert!(json["peakRssKiB"].as_u64().unwrap() > 0);
    }
    #[cfg(not(unix))]
    {
        assert!(snapshot.phases.is_empty());
        assert!(json.get("peakRssKiB").is_none());
    }
}
