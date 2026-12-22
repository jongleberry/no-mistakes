use super::{remaining_timeout, spawn_group, CLEANUP_TIMEOUT};
use std::io::{self, Read, Seek};
use std::process::{Command, Output, Stdio};
use wait_timeout::ChildExt;

/// Capture one evaluation without waiting for inherited pipe writers. Anonymous
/// handles hold only this launch's output and disappear when the handles close.
pub fn probe_output(command: &mut Command) -> io::Result<Output> {
    remaining_timeout()?;
    let mut stdout = tempfile::tempfile()?;
    let mut stderr = tempfile::tempfile()?;
    command
        .stdin(Stdio::null())
        .stdout(stdout.try_clone()?)
        .stderr(stderr.try_clone()?);
    let (mut child, tree) = spawn_group(command)?;
    let result = match remaining_timeout() {
        // Leave only the invocation's existing cleanup window to reap the
        // process and publish incomplete results. No independent SDK deadline.
        Ok(Some(left)) => child.wait_timeout(left.saturating_sub(CLEANUP_TIMEOUT)),
        Ok(None) => child.wait().map(Some),
        Err(error) => Err(error),
    };
    let cleanup = tree.terminate(&mut child).err();
    let status = match result {
        Ok(Some(status)) => status,
        other => {
            let _ = child.wait_timeout(CLEANUP_TIMEOUT);
            return super::cleanup_result(
                other
                    .err()
                    .unwrap_or_else(|| io::ErrorKind::TimedOut.into()),
                cleanup,
            );
        }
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
