use super::{remaining_timeout, spawn_group, CLEANUP_TIMEOUT};
use crate::invocation::deadline::{finish_probe, track_probe};
use std::io::{self, Read, Seek};
use std::process::{Command, ExitStatus, Output, Stdio};
use wait_timeout::ChildExt;

/// Capture one evaluation without waiting for inherited pipe writers. Anonymous
/// handles hold only this launch's output and disappear when the handles close.
pub fn probe_output(command: &mut Command, label: &str) -> io::Result<Output> {
    let timed = remaining_timeout()?.is_some();
    let mut stdout = tempfile::tempfile()?;
    let mut stderr = tempfile::tempfile()?;
    command
        .stdin(Stdio::null())
        .stdout(stdout.try_clone()?)
        .stderr(stderr.try_clone()?);
    // Without a deadline the caller owns cancellation. Inherit its foreground
    // group for Ctrl-C and avoid creating a suspended Windows job member.
    let status = if timed {
        wait_for_group(command, label)?
    } else {
        command.status()?
    };
    stdout.rewind()?;
    stderr.rewind()?;
    let mut output = Output {
        status,
        stdout: Vec::new(),
        stderr: Vec::new(),
    };
    stdout.read_to_end(&mut output.stdout)?;
    stderr.read_to_end(&mut output.stderr)?;
    Ok(output)
}

fn wait_for_group(command: &mut Command, label: &str) -> io::Result<ExitStatus> {
    let (mut child, tree) = spawn_group(command)?;
    track_probe(child.id(), label);
    let result = match remaining_timeout() {
        Ok(Some(left)) => child.wait_timeout(left),
        Ok(None) => child.wait().map(Some),
        Err(error) => Err(error),
    };
    finish_probe(child.id());
    let cleanup = tree.terminate(&mut child).err();
    match result {
        Ok(Some(status)) => Ok(status),
        other => {
            let _ = child.wait_timeout(CLEANUP_TIMEOUT);
            Err(super::fold_cleanup_error(
                other
                    .err()
                    .unwrap_or_else(|| io::ErrorKind::TimedOut.into()),
                cleanup,
            ))
        }
    }
}

#[cfg(unix)]
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests {
    use super::{probe_output, Command};
    use crate::invocation::{deadline::DeadlineGuard, deadline_test_lock};
    use std::time::Duration;

    #[test]
    fn probe_output_inherits_the_group_unless_the_deadline_owns_cleanup() {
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
                assert_eq!(result.unwrap_err().kind(), std::io::ErrorKind::TimedOut);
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
}
