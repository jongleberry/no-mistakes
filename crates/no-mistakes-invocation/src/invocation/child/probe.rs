use super::{remaining_timeout, spawn_group, wait, CLEANUP_TIMEOUT};
use crate::invocation::deadline::{finish_probe, track_probe};
use std::io::{self, Read, Seek};
use std::process::{Command, ExitStatus, Output, Stdio};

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
    let pid = child.id();
    wait_tracked_group(
        &mut child,
        pid,
        label,
        wait::wait_until_deadline,
        |child| {
            let error = tree.terminate(child).err();
            drop(tree);
            error
        },
        |child| {
            let _ = wait::wait_for(child, CLEANUP_TIMEOUT);
        },
    )?;
    child.wait()
}

fn wait_tracked_group<C, T>(
    child: &mut C,
    pid: u32,
    label: &str,
    wait: impl FnOnce(&mut C) -> io::Result<T>,
    terminate: impl FnOnce(&mut C) -> Option<io::Error>,
    reap: impl FnOnce(&mut C),
) -> io::Result<T> {
    track_probe(pid, label);
    let result = wait(child);
    finish_probe(pid, result.is_ok());
    let cleanup = terminate(child);
    match result {
        Ok(status) => Ok(status),
        Err(error) => {
            reap(child);
            Err(super::fold_cleanup_error(error, cleanup))
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "probe/tests.rs"]
mod tests;
