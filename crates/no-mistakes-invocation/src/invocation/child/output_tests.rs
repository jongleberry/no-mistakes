use super::{collect_output, configure_process_group, ProcessTree};
use std::io::{Error, ErrorKind};
use std::path::Path;
use std::process::Command;
use std::sync::mpsc::{channel, TryRecvError};

#[test]
fn stdout_completion_does_not_hide_a_stderr_deadline() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/invocation/child-output/exit.sh");
    let mut command = Command::new("sh");
    command.arg(fixture);
    configure_process_group(&mut command);
    let mut child = command.spawn().unwrap();
    let tree = ProcessTree::attach(&child);
    let status = child.wait().unwrap();
    assert!(status.success());

    let (stdout, stdout_reader) = channel();
    let (stderr, stderr_reader) = channel();
    stdout.send(Ok(b"ready".to_vec())).unwrap();
    stderr
        .send(Err(Error::new(ErrorKind::TimedOut, "stderr timed out")))
        .unwrap();
    let error = collect_output(
        status,
        [&stdout_reader, &stderr_reader],
        &mut child,
        &tree,
        (
            crate::invocation::clock::now(),
            std::time::Duration::from_secs(1),
        ),
    )
    .unwrap_err();

    assert_eq!(error.kind(), ErrorKind::TimedOut);
    assert!(matches!(stdout_reader.try_recv(), Err(TryRecvError::Empty)));
}

#[test]
fn probe_caps_inherited_pipes_and_running_children_without_an_invocation() {
    use std::time::Duration;
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/invocation/msbuild-stall/dotnet");
    let mut inherited = Command::new(fixture);
    inherited.arg("msbuild");
    let mut running = Command::new("sleep");
    running.arg("45");
    for mut command in [inherited, running] {
        let started = crate::invocation::clock::now();
        let error = super::probe_output(&mut command, Duration::from_millis(100)).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::TimedOut);
        assert!(started.elapsed() < Duration::from_secs(3));
    }
}
