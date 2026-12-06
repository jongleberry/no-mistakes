#[cfg(unix)]
#[test]
fn closed_stderr_subprocess_helper() {
    if std::env::var_os("NO_MISTAKES_CLOSED_PROGRESS_STDERR").is_none() {
        return;
    }
    // Closing stderr is confined to a child; the parent harness keeps its fd.
    // SAFETY: this isolated child closes only its stderr before constructing the progress output.
    unsafe {
        nix::libc::close(2);
    }
    let output = crate::diagnostics::progress::output::ProgressOutput::stderr();
    output.emit("best effort with closed stderr".to_string());
}

#[cfg(unix)]
#[test]
fn unavailable_stderr_descriptor_does_not_block_progress_shutdown() {
    use std::process::{Command, Stdio};
    use std::time::Duration;
    use wait_timeout::ChildExt;
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "diagnostics::stderr_dup::tests::closed_stderr_subprocess_helper",
            "--nocapture",
        ])
        .env("NO_MISTAKES_CLOSED_PROGRESS_STDERR", "1")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let status = child
        .wait_timeout(Duration::from_secs(3))
        .unwrap()
        .unwrap_or_else(|| {
            let _ = child.kill();
            let _ = child.wait();
            panic!("closed-stderr progress hung");
        });
    assert!(status.success());
}

#[test]
fn duplicate_stderr_clones_active_descriptor() {
    assert!(super::duplicate_stderr().is_ok());
}
