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
    super::wait::wait_until_deadline(&mut child).unwrap();

    let (stdout, stdout_reader) = channel();
    let (stderr, stderr_reader) = channel();
    stdout.send(Ok(b"ready".to_vec())).unwrap();
    stderr
        .send(Err(Error::new(ErrorKind::TimedOut, "stderr timed out")))
        .unwrap();
    let error = collect_output([&stdout_reader, &stderr_reader], &mut child, tree).unwrap_err();

    assert!(child.wait().unwrap().success());
    assert_eq!(error.kind(), ErrorKind::TimedOut);
    assert!(matches!(stdout_reader.try_recv(), Err(TryRecvError::Empty)));
}
