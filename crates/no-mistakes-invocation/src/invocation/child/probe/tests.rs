use super::wait_tracked_group;
use crate::invocation::child::wait::wait_until_deadline_with;
use crate::invocation::deadline::{
    active_deadline, check_timeout, timeout_diagnostic, DeadlineGuard,
};
use crate::invocation::{clock, deadline_test_lock};
use std::collections::VecDeque;
use std::io::{self, ErrorKind};
use std::time::Duration;

#[cfg(unix)]
#[test]
fn probe_output_inherits_the_group_unless_the_deadline_owns_cleanup() {
    use super::{probe_output, Command};
    use nix::unistd::{getpgrp, Pid};
    let _serial = deadline_test_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    for timed in [false, true] {
        let directory = tempfile::tempdir().unwrap();
        let log = directory.path().join("identity");
        let mut command = Command::new(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../fixtures/invocation/msbuild-stall/dotnet"),
        );
        command
            .arg("msbuild")
            .env("MSBUILD_TEST_MODE", "group")
            .env("MSBUILD_TEST_LOG", &log);
        if timed {
            command.arg("stall");
        }
        let _guard = DeadlineGuard::install_for_invocation(
            timed.then_some(Duration::from_secs(3)),
            Some(std::thread::current().id()),
        )
        .unwrap();
        let result = probe_output(&mut command, "dotnet msbuild");
        let identity = std::fs::read_to_string(&log).unwrap();
        let ids: Vec<_> = identity
            .split_whitespace()
            .map(|s| Pid::from_raw(s.parse().unwrap()))
            .collect();
        let [pid, group] = ids[..] else {
            panic!("{identity}")
        };
        if timed {
            assert_eq!(group, pid);
            assert_eq!(result.unwrap_err().kind(), ErrorKind::TimedOut);
            assert_eq!(
                nix::sys::signal::killpg(group, None),
                Err(nix::errno::Errno::ESRCH)
            );
        } else {
            assert_eq!(group, getpgrp());
            assert_eq!(result.unwrap().stdout, b"completed");
        }
    }
}

#[test]
fn early_wait_return_does_not_drop_probe_label_or_fail_early() {
    let _serial = deadline_test_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let label = "dotnet msbuild src/App/App.csproj";
    let guard = DeadlineGuard::install_for_invocation(
        Some(Duration::from_secs(30)),
        Some(std::thread::current().id()),
    )
    .unwrap();

    // Process exits after an early `Ok(None)`: wait continues and label clears.
    let mut remaining = VecDeque::from([
        Ok(Some(Duration::from_micros(500))),
        Ok(Some(Duration::from_micros(500))),
    ]);
    let mut waits = VecDeque::from([Ok(None), Ok(Some(0))]);
    let mut terminated = false;
    let mut reaped = false;
    let status = wait_tracked_group(
        &mut (),
        101,
        label,
        |child| {
            wait_until_deadline_with(
                child,
                || remaining.pop_front().unwrap(),
                |(), _| waits.pop_front().unwrap(),
                |()| panic!("unbounded wait must not run while a deadline is active"),
            )
        },
        |()| {
            terminated = true;
            None
        },
        |()| reaped = true,
    );
    assert_eq!(status.unwrap(), 0);
    assert!(terminated);
    assert!(!reaped);
    assert!(
        !timeout_diagnostic(Duration::from_secs(4), "check.prepare").contains(label),
        "exited probe must clear its label while time remains"
    );

    // Process still running past an early `Ok(None)` until deadline expires:
    // keep the probe label even though the active guard still has time left.
    let mut remaining = VecDeque::from([
        Ok(Some(Duration::from_micros(500))),
        Err(io::Error::new(ErrorKind::TimedOut, "command timed out")),
    ]);
    let mut waits = VecDeque::from([Ok(None)]);
    let mut terminated = false;
    let mut reaped = false;
    let error = wait_tracked_group(
        &mut (),
        102,
        label,
        |child| {
            wait_until_deadline_with::<(), i32>(
                child,
                || remaining.pop_front().unwrap(),
                |(), _| waits.pop_front().unwrap(),
                |()| panic!("unbounded wait must not run while a deadline is active"),
            )
        },
        |()| {
            terminated = true;
            None
        },
        |()| reaped = true,
    )
    .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::TimedOut);
    assert!(terminated);
    assert!(reaped);
    active_deadline()
        .write()
        .unwrap()
        .as_mut()
        .unwrap()
        .expires_at = clock::now();
    let message = check_timeout().unwrap_err().to_string();
    assert!(
        message.ends_with(&format!("while running {label}")),
        "{message}"
    );
    drop(guard);
}
