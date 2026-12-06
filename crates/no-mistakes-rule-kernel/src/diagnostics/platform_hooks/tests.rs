use super::registered;
use crate::diagnostics::InvocationObserver;
use std::process::Command;

const UNREGISTERED_PROGRESS_ENV: &str = "NO_MISTAKES_TEST_UNREGISTERED_PROGRESS";

#[cfg(debug_assertions)]
#[test]
fn unregistered_progress_subprocess_helper() {
    if std::env::var_os(UNREGISTERED_PROGRESS_ENV).is_none() {
        return;
    }
    let panic = std::panic::catch_unwind(|| {
        let _ = InvocationObserver::with_progress(false, true);
    });
    assert!(
        panic.is_err(),
        "progress observer construction must require registered platform hooks"
    );
    assert!(!registered());
}

#[cfg(debug_assertions)]
#[test]
fn unregistered_progress_observer_is_rejected_in_debug_builds() {
    let output = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "diagnostics::platform_hooks::tests::unregistered_progress_subprocess_helper",
            "--nocapture",
        ])
        .env(UNREGISTERED_PROGRESS_ENV, "1")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "unregistered progress subprocess did not enforce the guard: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}
