use super::wait_until_deadline_with;
use std::collections::VecDeque;
use std::io::{self, ErrorKind};
use std::time::Duration;

#[test]
fn early_wait_return_retries_until_child_exits() {
    let mut remaining = VecDeque::from([
        Ok(Some(Duration::from_micros(500))),
        Ok(Some(Duration::from_micros(500))),
    ]);
    let mut waits = VecDeque::from([Ok(None), Ok(Some(0))]);
    let mut wait_calls = 0;

    let status = wait_until_deadline_with(
        &mut (),
        || remaining.pop_front().unwrap(),
        |(), _| {
            wait_calls += 1;
            waits.pop_front().unwrap()
        },
        |()| panic!("unbounded wait must not run while a deadline is active"),
    );

    assert_eq!(status.unwrap(), 0);
    assert_eq!(wait_calls, 2);
}

#[test]
fn early_wait_return_waits_out_deadline_before_timing_out() {
    let mut remaining = VecDeque::from([
        Ok(Some(Duration::from_micros(900))),
        Ok(Some(Duration::from_micros(200))),
        Err(io::Error::new(ErrorKind::TimedOut, "command timed out")),
    ]);
    let mut waits = VecDeque::from([Ok(None), Ok(None)]);
    let mut wait_calls = 0;

    let error = wait_until_deadline_with::<(), i32>(
        &mut (),
        || remaining.pop_front().unwrap(),
        |(), _| {
            wait_calls += 1;
            waits.pop_front().unwrap()
        },
        |()| panic!("unbounded wait must not run while a deadline is active"),
    )
    .unwrap_err();

    assert_eq!(error.kind(), ErrorKind::TimedOut);
    assert_eq!(wait_calls, 2);
}

#[test]
fn cleared_deadline_switches_to_unbounded_wait() {
    let mut remaining = VecDeque::from([Ok(Some(Duration::from_micros(500))), Ok(None)]);
    let mut waits = VecDeque::from([Ok(None)]);

    let status = wait_until_deadline_with(
        &mut (),
        || remaining.pop_front().unwrap(),
        |(), _| waits.pop_front().unwrap(),
        |()| Ok(7),
    );

    assert_eq!(status.unwrap(), 7);
}

#[test]
fn wait_error_propagates_without_retrying() {
    let mut wait_calls = 0;

    let error = wait_until_deadline_with::<(), i32>(
        &mut (),
        || Ok(Some(Duration::from_millis(5))),
        |(), _| {
            wait_calls += 1;
            Err(io::Error::other("wait failed"))
        },
        |()| panic!("unbounded wait must not run on wait error"),
    )
    .unwrap_err();

    assert_eq!(error.kind(), ErrorKind::Other);
    assert_eq!(wait_calls, 1);
}

#[cfg(unix)]
#[test]
fn a_failed_watch_of_a_running_child_is_an_error_instead_of_a_retry() {
    let mut child = std::process::Command::new("sleep")
        .arg("60")
        .spawn()
        .unwrap();
    let error = super::unix::wait_watching(&mut child, Duration::from_secs(5), |_| {
        Err(io::Error::from(ErrorKind::Unsupported))
    })
    .unwrap_err();
    child.kill().unwrap();
    child.wait().unwrap();
    assert_eq!(error.kind(), ErrorKind::Unsupported);
}

#[cfg(unix)]
#[test]
fn watching_a_process_that_is_not_a_child_fails() {
    let error = super::unix::block_until_exit(std::process::id()).unwrap_err();
    assert_eq!(error.raw_os_error(), Some(nix::libc::ECHILD));
}

#[cfg(windows)]
#[test]
fn wait_duration_pads_sub_millisecond_remainders_without_overflow() {
    use super::windows::wait_duration;
    assert_eq!(
        wait_duration(Duration::from_micros(500)),
        Duration::from_micros(1500)
    );
    assert_eq!(wait_duration(Duration::MAX), Duration::MAX);
}

#[cfg(unix)]
#[test]
fn leader_remains_waitable_until_group_cleanup() {
    assert_leader_waitable();
    let _deadline = crate::invocation::install_test_deadline(Duration::from_secs(5)).unwrap();
    assert_leader_waitable();
}

#[cfg(unix)]
fn assert_leader_waitable() {
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/invocation/child-output/exit.sh");
    let mut command = std::process::Command::new("sh");
    command.arg(fixture);
    super::super::configure_process_group(&mut command);
    let mut child = command.spawn().unwrap();
    super::wait_until_deadline(&mut child).unwrap();
    let group = child.id() as i32;
    let observed = super::owns_leader(group);
    assert!(child.wait().unwrap().success());
    assert!(observed, "cleanup must still own the group number");
    assert!(!super::owns_leader(group));
}

#[cfg(unix)]
#[test]
fn deadline_terminates_only_registered_groups() {
    use super::super::{process_tree, ParentSignalForwardingGuard, ProcessTree};
    use std::os::unix::process::ExitStatusExt;
    use std::process::{Command, Stdio};

    crate::invocation::test_worker_process::run_isolated(
        module_path!(),
        "deadline_terminates_only_registered_groups",
        "NO_MISTAKES_REGISTERED_GROUP_SUBPROCESS",
        || {
            let _forwarder = ParentSignalForwardingGuard::install(true).unwrap();
            // Both children block on stdin until signaled or waited on.
            let spawn = || {
                let mut command = Command::new("cat");
                command.stdin(Stdio::piped());
                process_tree::configure_process_group(&mut command);
                let child = command.spawn().unwrap();
                let tree = ProcessTree::attach(&child);
                (child, tree)
            };
            let (mut active, registered) = spawn();
            let (mut detached, registration) = spawn();
            drop(registration);
            process_tree::terminate_registered_groups();
            drop(registered);
            assert_eq!(active.wait().unwrap().signal(), Some(libc::SIGKILL));
            assert!(detached.wait().unwrap().success());
        },
    );
}
