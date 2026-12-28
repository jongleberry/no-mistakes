//! A deadline wait must not depend on, or change, the host's signal handlers.
//! Dispositions are process-wide, so every body runs in its own process.

use super::{command_output, probe_output, stream::stream_command_lines};
use crate::invocation::install_test_deadline;
use crate::invocation::test_worker_process::run_isolated;
use nix::libc;
use nix::sys::signal::{sigaction, SaFlags, SigAction, SigHandler, SigSet, Signal};
use std::io;
use std::process::Command;
use std::time::Duration;

type Call = fn(&mut Command) -> io::Result<()>;

const CALLS: [(&str, Call); 3] = [
    ("command_output", |command| {
        command_output(command).map(drop)
    }),
    ("stream_command_lines", |command| {
        stream_command_lines(command, 1024, &mut |_| Ok(())).map(drop)
    }),
    ("probe_output", |command| {
        probe_output(command, "probe").map(drop)
    }),
];

/// Still running when the wait starts. The streaming call waits only after
/// stdout ends, so stdout closes before the delay.
fn running_child() -> Command {
    let mut command = Command::new("sh");
    command.args(["-c", "printf 'done\\n'; exec 1>&-; sleep 0.2"]);
    command
}

fn set_sigchld(handler: SigHandler) {
    let action = SigAction::new(handler, SaFlags::SA_RESTART, SigSet::empty());
    // SAFETY: the only handler passed here does nothing, so it is signal-safe.
    unsafe { sigaction(Signal::SIGCHLD, &action) }.unwrap();
}

fn sigchld_disposition() -> (usize, libc::c_int) {
    // SAFETY: a null new action only reads the current one into zeroed storage.
    unsafe {
        let mut current: libc::sigaction = std::mem::zeroed();
        let status = libc::sigaction(libc::SIGCHLD, std::ptr::null(), &mut current);
        assert_eq!(status, 0);
        (current.sa_sigaction, current.sa_flags)
    }
}

extern "C" fn host_handler(_: libc::c_int) {}

/// What a Node host does around a child of its own: install a handler, run the
/// child, and restore the default once no child is left.
fn host_runs_a_child() {
    set_sigchld(SigHandler::Handler(host_handler));
    assert!(Command::new("true").status().unwrap().success());
    set_sigchld(SigHandler::SigDfl);
}

fn calls_succeed_after_the_host_ran_a_child_body() {
    let _deadline = install_test_deadline(Duration::from_secs(8)).unwrap();
    for (name, call) in CALLS {
        call(&mut running_child()).unwrap_or_else(|error| panic!("first {name}: {error}"));
        host_runs_a_child();
        call(&mut running_child()).unwrap_or_else(|error| panic!("second {name}: {error}"));
    }
}

#[test]
fn calls_succeed_after_the_host_ran_a_child() {
    run_isolated(
        module_path!(),
        "calls_succeed_after_the_host_ran_a_child",
        "NO_MISTAKES_HOST_CHILD_SUBPROCESS",
        calls_succeed_after_the_host_ran_a_child_body,
    );
}

fn calls_leave_the_sigchld_disposition_body() {
    let _deadline = install_test_deadline(Duration::from_secs(8)).unwrap();
    let before = sigchld_disposition();
    for (name, call) in CALLS {
        call(&mut running_child()).unwrap();
        assert_eq!(sigchld_disposition(), before, "after {name}");
    }
}

#[test]
fn calls_leave_the_sigchld_disposition() {
    run_isolated(
        module_path!(),
        "calls_leave_the_sigchld_disposition",
        "NO_MISTAKES_DISPOSITION_SUBPROCESS",
        calls_leave_the_sigchld_disposition_body,
    );
}

fn assert_descendant_stopped<T>(name: &str, run: impl FnOnce(&mut Command) -> T) -> T {
    use std::io::Read;
    use std::os::fd::AsRawFd;
    use std::os::unix::net::UnixStream;
    use std::os::unix::process::CommandExt;

    let directory = tempfile::tempdir().unwrap();
    let log = directory.path().join("descendant");
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/invocation/child-output/background.sh");
    let (mut reader, writer) = UnixStream::pair().unwrap();
    let mut command = Command::new("sh");
    command.arg(fixture).arg(&log);
    // SAFETY: only the child clears close-on-exec on its own socket copy.
    // fcntl is async-signal-safe and the closure owns the descriptor.
    unsafe {
        command.pre_exec(move || {
            if libc::fcntl(writer.as_raw_fd(), libc::F_SETFD, 0) == -1 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let result = run(&mut command);
    drop(command);
    let pid = std::fs::read_to_string(log).unwrap();
    assert!(pid.trim().parse::<u32>().is_ok());
    // EOF observes exit even when the orphan is waiting for init to reap it.
    // Darwin can reject SO_RCVTIMEO after the peer has already closed.
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || sender.send(reader.read(&mut [0])));
    let read = receiver
        .recv_timeout(Duration::from_secs(1))
        .unwrap_or_else(|error| {
            panic!(
                "{name}: descendant {} kept its socket open: {error}",
                pid.trim()
            )
        });
    assert_eq!(read.unwrap(), 0);
    result
}

fn a_host_that_ignores_sigchld_gets_the_wait_error_body() {
    set_sigchld(SigHandler::SigIgn);
    let _deadline = install_test_deadline(Duration::from_secs(8)).unwrap();
    for (name, call) in CALLS {
        // The kernel discards the status, so the wait cannot succeed.
        let error = call(&mut running_child()).unwrap_err();
        assert_eq!(error.raw_os_error(), Some(libc::ECHILD), "{name}: {error}");
        assert_descendant_stopped(name, |command| {
            let error = call(command).unwrap_err();
            assert_eq!(error.raw_os_error(), Some(libc::ECHILD), "{name}: {error}");
        });
    }
    let _forwarder = super::ParentSignalForwardingGuard::install(true).unwrap();
    let (mut child, tree) = assert_descendant_stopped("deadline forwarding", |command| {
        let (mut child, tree) = super::spawn_group(command).unwrap();
        let error = super::wait::wait_until_deadline(&mut child).unwrap_err();
        assert_eq!(error.raw_os_error(), Some(libc::ECHILD));
        super::process_tree::terminate_registered_groups();
        (child, tree)
    });
    // Only exercise duplicate cleanup once the sweep alone has proved EOF.
    tree.terminate(&mut child).unwrap();
}

#[test]
fn a_host_that_ignores_sigchld_gets_the_wait_error() {
    run_isolated(
        module_path!(),
        "a_host_that_ignores_sigchld_gets_the_wait_error",
        "NO_MISTAKES_IGNORED_SIGCHLD_SUBPROCESS",
        a_host_that_ignores_sigchld_gets_the_wait_error_body,
    );
}

fn a_child_past_the_deadline_is_killed_and_reaped_body() {
    let directory = tempfile::tempdir().unwrap();
    for (name, call) in CALLS {
        let log = directory.path().join(name);
        let mut command = Command::new("sh");
        command
            .args(["-c", "echo $$ > \"$1\"; exec 1>&-; exec sleep 60", "sh"])
            .arg(&log);
        let _deadline = install_test_deadline(Duration::from_secs(1)).unwrap();
        let error = call(&mut command).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::TimedOut, "{name}: {error}");
        let pid: i32 = std::fs::read_to_string(&log)
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        // A zombie still accepts signal 0, so ESRCH means it was reaped.
        assert_eq!(
            nix::sys::signal::kill(nix::unistd::Pid::from_raw(pid), None),
            Err(nix::errno::Errno::ESRCH),
            "{name}"
        );
    }
}

#[test]
fn a_child_past_the_deadline_is_killed_and_reaped() {
    run_isolated(
        module_path!(),
        "a_child_past_the_deadline_is_killed_and_reaped",
        "NO_MISTAKES_REAP_SUBPROCESS",
        a_child_past_the_deadline_is_killed_and_reaped_body,
    );
}
