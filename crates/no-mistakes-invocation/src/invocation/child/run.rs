use super::{cleanup_wait_error, collect_output, spawn_group, spawn_reader, wait};
use crate::invocation::deadline::remaining_timeout;
use std::io::Write;
use std::process::{Child, Command, Output, Stdio};

/// Run a child process without allowing it to outlive the active invocation deadline.
pub fn command_output(command: &mut Command) -> std::io::Result<Output> {
    if remaining_timeout()?.is_none() {
        return command.output();
    }
    command.stdin(Stdio::null());
    supervised_output(command, None)
}

/// [`command_output`] for a child that reads `input` from its stdin.
pub fn command_output_with_input(command: &mut Command, input: Vec<u8>) -> std::io::Result<Output> {
    command.stdin(Stdio::piped());
    if remaining_timeout()?.is_some() {
        return supervised_output(command, Some(input));
    }
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn()?;
    feed(&mut child, input);
    child.wait_with_output()
}

/// Write from a thread: a child that answers while it reads would otherwise
/// block on a full stdout pipe while we block on its full stdin pipe.
fn feed(child: &mut Child, input: Vec<u8>) {
    let mut stdin = child.stdin.take().expect("child stdin must be piped");
    // A child that exits early reports the failure in its status.
    std::thread::spawn(move || stdin.write_all(&input));
}

fn supervised_output(command: &mut Command, input: Option<Vec<u8>>) -> std::io::Result<Output> {
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let (mut child, process_tree) = spawn_group(command)?;
    if let Some(input) = input {
        feed(&mut child, input);
    }
    let stdout = child.stdout.take().expect("child stdout must be piped");
    let stderr = child.stderr.take().expect("child stderr must be piped");
    let stdout_reader = spawn_reader(stdout);
    let stderr_reader = spawn_reader(stderr);

    let status = match wait::wait_until_deadline(&mut child) {
        Ok(status) => status,
        Err(err) => {
            return cleanup_wait_error(child, &process_tree, stdout_reader, stderr_reader, err)
        }
    };
    collect_output(
        status,
        [&stdout_reader, &stderr_reader],
        &mut child,
        &process_tree,
    )
}
