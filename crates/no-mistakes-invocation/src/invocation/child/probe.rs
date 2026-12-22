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
