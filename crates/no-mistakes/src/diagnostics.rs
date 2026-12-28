//! Invocation-scoped performance diagnostics.
//!
//! An observer is only constructed for an explicitly instrumented invocation.
//! Callers must keep the disabled state as `None`, so adding instrumentation to
//! a hot path does not even read the clock during an ordinary invocation.

mod hooks;
mod memory;
pub(crate) mod platform_hooks;
mod resources_usage;
mod stderr_dup;
pub(crate) mod ts_facts_hooks;

#[cfg(feature = "test-support")]
#[doc(hidden)]
pub fn ensure_ts_facts_hooks_registered() {
    ts_facts_hooks::ensure_registered();
}

use std::sync::Arc;

pub(crate) use no_mistakes_rule_kernel::diagnostics::hot_files;
pub use no_mistakes_rule_kernel::diagnostics::{
    current, current_timing_kind, measure_if_enabled, progress_for_request, with_observer,
    with_timing_kind, ActiveSpanSnapshot, CompletedSpanSnapshot, DiagnosticFilePass,
    DiagnosticRequestGuard, DiagnosticTiming, DiagnosticsSnapshot, HotFileDiagnostic,
    InvocationGuard, InvocationObserver, LegacyDiagnosticsGuard, PhaseResourceDiagnostic,
    ProgressGuard, ProgressSnapshot, TimingDiagnostic, TimingKind, VerboseDiagnostics,
};
#[doc(hidden)]
pub use no_mistakes_rule_kernel::diagnostics::{
    print_stderr, progress, record_ast_walk, render_timeout_stderr,
};

#[derive(clap::Args, Debug, Clone, Copy)]
pub struct DiagnosticsArgs {
    /// Print invocation phase timings to stderr.
    #[arg(long, global = true)]
    timings: bool,
    /// Print fine-grained timings and deterministic work counters to stderr.
    /// This implies `--timings`.
    #[arg(long, global = true)]
    verbose_timings: bool,
    /// Flush active phase snapshots to stderr periodically. Implies `--timings`.
    #[arg(long, global = true)]
    progress: bool,
    /// Active phase snapshot interval in milliseconds. Requires `--progress`.
    #[arg(long, global = true, value_name = "MILLISECONDS", default_value_t = 1000, value_parser = clap::value_parser!(u64).range(1..), requires = "progress")]
    progress_interval: u64,
}

impl DiagnosticsArgs {
    pub fn observer(self) -> Option<Arc<InvocationObserver>> {
        platform_hooks::ensure_registered();
        (self.timings || self.verbose_timings || self.progress)
            .then(|| InvocationObserver::with_progress(self.verbose_timings, self.progress))
    }
    pub fn progress_interval(self) -> Option<std::time::Duration> {
        self.progress
            .then(|| std::time::Duration::from_millis(self.progress_interval))
    }
}

impl Default for DiagnosticsArgs {
    fn default() -> Self {
        Self {
            timings: false,
            verbose_timings: false,
            progress: false,
            progress_interval: 1000,
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "diagnostics/resources_usage_tests.rs"]
mod resources_usage_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
