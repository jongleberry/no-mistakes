//! Invocation-scoped performance diagnostics.
//!
//! An observer is only constructed for an explicitly instrumented invocation.
//! Callers must keep the disabled state as `None`, so adding instrumentation to
//! a hot path does not even read the clock during an ordinary invocation.

#[doc(hidden)]
pub mod context;
#[doc(hidden)]
pub mod hot_files;
#[doc(hidden)]
pub mod memory;
mod observer;
pub mod platform_hooks;
#[doc(hidden)]
pub mod progress;
mod report;
mod request;
mod resources;
mod timeout;

pub use context::{
    current, current_timing_kind, measure_if_enabled, with_observer, with_timing_kind,
    InvocationGuard, LegacyDiagnosticsGuard,
};
pub use hot_files::FilePass as DiagnosticFilePass;
pub use observer::{DiagnosticsSnapshot, InvocationObserver, TimingDiagnostic, TimingKind};
pub use platform_hooks::{
    register_observer_install_hook, register_platform_hooks, DiagnosticsPlatformHooks,
    ResourceUsage,
};
pub use progress::{ActiveSpanSnapshot, CompletedSpanSnapshot, ProgressGuard, ProgressSnapshot};
pub use report::{
    DiagnosticTiming, HotFileDiagnostic, PhaseResourceDiagnostic, VerboseDiagnostics,
};
pub use request::{progress_for_request, DiagnosticRequestGuard};
#[doc(hidden)]
pub use timeout::render_timeout_stderr;

/// Count one AST visitor walk when verbose timings are enabled.
pub fn record_ast_walk() {
    if let Some(observer) = current() {
        observer.increment("ast.walks", 1);
    }
}

/// Preserve ordinary stderr messages while CLI progress uses bounded output.
pub fn print_stderr(message: std::fmt::Arguments<'_>) {
    if !current().is_some_and(|observer| {
        observer.progress_enabled() && observer.emit_progress_output(format!("{message}\n"))
    }) {
        eprintln!("{message}");
    }
}

#[cfg(test)]
mod tests;
