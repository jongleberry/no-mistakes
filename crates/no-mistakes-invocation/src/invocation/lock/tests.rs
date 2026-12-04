use super::{acquire_lock, acquire_lock_from, classify_try_lock, TryLockOutcome};
use crate::invocation::lock_location::create_lock_directory;
use crate::invocation::{InvocationError, InvocationErrorKind, InvocationGuard, InvocationOptions};
use std::fs::TryLockError;
use std::path::Path;
use std::time::Duration;

#[test]
fn cargo_test_invocations_leave_no_per_process_lock_files() {
    let guard = InvocationGuard::acquire(InvocationOptions::default()).unwrap();
    assert_eq!(
        crate::invocation::lock_status().unwrap().state,
        crate::invocation::LockState::Held
    );
    drop(guard);

    let directory = std::env::temp_dir().join("no-mistakes-test-locks");
    let pid = std::process::id();
    assert!(!directory.join(format!("{pid}.lock")).exists());
    assert!(!directory.join(format!("{pid}.lock.holder")).exists());
}

#[test]
fn lock_system_errors_surface_through_try_lock_classification() {
    let path = Path::new("synthetic-invocation.lock");
    let TryLockOutcome::Failed(error) = classify_try_lock(
        Err(TryLockError::Error(std::io::Error::other(
            "synthetic lock failure",
        ))),
        path,
        false,
    ) else {
        panic!("expected a classified lock failure");
    };
    assert!(error.to_string().contains(&path.display().to_string()));
    assert!(format!("{error:#}").contains("synthetic lock failure"));
}

#[test]
fn lock_busy_errors_surface_when_fail_on_lock_is_set() {
    let TryLockOutcome::Failed(error) =
        classify_try_lock(Err(TryLockError::WouldBlock), Path::new("busy.lock"), true)
    else {
        panic!("expected a busy lock failure");
    };
    assert_eq!(
        error.downcast_ref::<InvocationError>().unwrap().kind(),
        InvocationErrorKind::LockBusy
    );
}

#[test]
fn create_lock_directory_reports_when_the_path_is_a_file() {
    let file = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/invocation/not-a-directory/not-a-directory"
    ));
    let error = create_lock_directory(file).unwrap_err();
    let error = error.to_string();
    assert!(error.contains("creating no-mistakes invocation lock directory"));
    assert!(error.contains(&file.display().to_string()));
}

#[test]
fn acquire_lock_reports_when_the_path_is_a_directory() {
    let tmp = tempfile::tempdir().unwrap();
    let error = acquire_lock(tmp.path(), Some(Duration::from_millis(1)), false).unwrap_err();
    assert!(error.to_string().contains("opening invocation lock"));
}

#[test]
fn classify_try_lock_accepts_and_waits() {
    let path = Path::new("wait.lock");
    assert!(matches!(
        classify_try_lock(Ok(()), path, false),
        TryLockOutcome::Acquired
    ));
    assert!(matches!(
        classify_try_lock(Err(TryLockError::WouldBlock), path, false),
        TryLockOutcome::Wait
    ));
}

#[test]
fn anchored_acquisition_budget_includes_work_before_opening_the_file() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("owned.lock");
    let budget = Duration::from_millis(10);
    let started = super::clock::now();
    let (sender, receiver) = std::sync::mpsc::channel::<()>();
    assert_eq!(
        receiver.recv_timeout(budget),
        Err(std::sync::mpsc::RecvTimeoutError::Timeout)
    );
    drop(sender);
    let error = acquire_lock_from(&path, Some(budget), false, Some(started)).unwrap_err();
    assert_eq!(
        error.downcast_ref::<InvocationError>().unwrap().kind(),
        InvocationErrorKind::LockTimeout
    );
    // Expiry drops the opened file without claiming/writing its holder identity.
    assert!(std::fs::read(&path).unwrap().is_empty());
    let ordinary = acquire_lock(&path, Some(Duration::ZERO), false).unwrap();
    drop(ordinary);
}

#[path = "holder_tests.rs"]
mod holder_tests;
