use super::*;

#[test]
fn duplicate_stderr_flushes_without_error() {
    let mut writer = duplicate_stderr().unwrap();
    assert_eq!(writer.write(b"").unwrap(), 0);
    writer.flush().unwrap();
}

#[cfg(unix)]
#[test]
fn closed_stderr_subprocess_helper() {
    if std::env::var_os("NO_MISTAKES_CLOSED_PLATFORM_STDERR").is_none() {
        return;
    }
    // SAFETY: this isolated child closes only its stderr before duplicating it.
    unsafe {
        libc::close(2);
    }
    assert!(duplicate_stderr().is_err());
}

#[cfg(unix)]
#[test]
fn unavailable_stderr_descriptor_returns_error() {
    use std::process::{Command, Stdio};
    use std::time::Duration;
    use wait_timeout::ChildExt;

    let filter = module_path!()
        .split_once("::")
        .map_or("platform::stdio::tests", |(_, rest)| rest);
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            &format!("{filter}::closed_stderr_subprocess_helper"),
            "--nocapture",
        ])
        .env("NO_MISTAKES_CLOSED_PLATFORM_STDERR", "1")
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
            panic!("closed-stderr duplicate_stderr hung");
        });
    assert!(status.success());
}
