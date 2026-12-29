use super::{active_deadline, current_phase, timeout_diagnostic};
#[path = "output.rs"]
mod output;
use crate::invocation::clock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub(super) fn watch_deadline(
    cancel: Arc<AtomicBool>,
    expires_at: Instant,
    timeout: Duration,
    observer: Option<Arc<dyn crate::hooks::DiagnosticsObserver>>,
    output: crate::invocation::CliErrorOutput,
) {
    loop {
        if cancel.load(Ordering::Acquire) {
            return;
        }
        let now = clock::now();
        if now >= expires_at {
            if cancel.load(Ordering::Acquire) || !deadline_still_active(expires_at) {
                return;
            }
            report_timeout(timeout, current_phase(), observer, output);
            crate::invocation::child::process_tree::terminate_registered_groups();
            terminate_now(124);
        }
        std::thread::sleep(
            expires_at
                .saturating_duration_since(now)
                .min(Duration::from_millis(200)),
        );
    }
}

pub(super) fn report_timeout(
    timeout: Duration,
    phase: &str,
    observer: Option<Arc<dyn crate::hooks::DiagnosticsObserver>>,
    output: crate::invocation::CliErrorOutput,
) {
    let error: anyhow::Error = crate::invocation::InvocationError::new(
        crate::invocation::InvocationErrorKind::CommandTimeout,
        timeout_diagnostic(timeout, phase),
    )
    .with_phase(phase)
    .into();
    if let Some(report) = output.report_or_wait(&error) {
        output::emit(format!("{report}\n"), output.clone());
    }
    output.emit_stderr(&error, || {
        // There is no partial analysis to snapshot during acquisition.
        let observer = observer.filter(|_| phase != "invocation.lock");
        crate::hooks::render_timeout_stderr(observer, error.to_string());
    });
}

fn terminate_now(code: i32) -> ! {
    // Bypass C/Node atexit destructors (such as libuv worker-pool teardown),
    // which can block waiting for the stalled command thread that triggered this watchdog.
    #[cfg(unix)]
    // SAFETY: _exit terminates the current process immediately with the given status code.
    unsafe {
        libc::_exit(code);
    }
    #[cfg(windows)]
    // SAFETY: TerminateProcess on GetCurrentProcess terminates this process immediately.
    unsafe {
        windows_sys::Win32::System::Threading::TerminateProcess(
            windows_sys::Win32::System::Threading::GetCurrentProcess(),
            code as u32,
        );
        #[expect(
            clippy::exit,
            reason = "Fallback only if TerminateProcess unexpectedly returns"
        )]
        std::process::exit(code);
    }
}

fn deadline_still_active(expires_at: Instant) -> bool {
    active_deadline()
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .is_some_and(|deadline| !deadline.committed && deadline.expires_at == expires_at)
}
