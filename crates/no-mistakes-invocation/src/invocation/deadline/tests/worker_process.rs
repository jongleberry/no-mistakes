use std::io::Read;
use std::process::{Command, Stdio};
use std::thread::JoinHandle;
use std::time::Duration;

pub(super) fn run_isolated(module: &str, test: &str, guard: &str, body: impl FnOnce()) {
    if std::env::var_os(guard).is_some() {
        body();
        eprintln!("{guard}: completed");
        return;
    }

    let test_name = exact_test_name(module, test);
    let mut child = Command::new(std::env::current_exe().expect("test executable"))
        .args(["--exact", &test_name, "--nocapture"])
        .env(guard, "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("isolated test process");
    // Drain both pipes while the child runs so a timeout can still show what
    // it printed, and so a chatty child cannot block on a full pipe.
    let stdout = drain(child.stdout.take().expect("piped stdout"));
    let stderr = drain(child.stderr.take().expect("piped stderr"));
    // wait_timeout on Unix depends on SIGCHLD delivery after its initial
    // status check. Observe this child directly even if no signal arrives.
    let started = super::clock::now();
    let bound = Duration::from_secs(10);
    let status = poll_until(
        || bound.saturating_sub(started.elapsed()),
        || child.try_wait().expect("poll isolated test process"),
    );
    let Some(status) = status else {
        let child_state = child.try_wait();
        let elapsed = started.elapsed();
        let _ = child.kill();
        let _ = child.wait();
        panic!(
            "isolated test process exceeded its 10 second bound: {test_name}; child status at {elapsed:?}: {child_state:?}\nstdout:\n{}\nstderr:\n{}",
            collected(stdout),
            collected(stderr)
        );
    };
    let stdout = collected(stdout);
    let stderr = collected(stderr);
    assert!(
        status.success(),
        "isolated test process failed: {test_name} ({status})\nstdout:\n{stdout}\nstderr:\n{stderr}"
    );
    let marker = format!("{guard}: completed");
    assert!(
        stderr.contains(marker.as_str()),
        "isolated test process did not execute the guarded test: {test_name}\nstderr:\n{stderr}"
    );
}

fn drain(mut pipe: impl Read + Send + 'static) -> JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = pipe.read_to_end(&mut bytes);
        bytes
    })
}

fn collected(reader: JoinHandle<Vec<u8>>) -> String {
    String::from_utf8_lossy(&reader.join().unwrap_or_default()).into_owned()
}

fn exact_test_name(module: &str, test: &str) -> String {
    let crate_prefix = format!("{}::", env!("CARGO_CRATE_NAME"));
    let module = module.strip_prefix(&crate_prefix).unwrap_or(module);
    format!("{module}::{test}")
}

#[cfg(unix)]
#[test]
fn isolated_acquisition_observes_exit_with_sigchld_blocked() {
    use nix::sys::signal::{SigSet, Signal};

    // Only the new test process should inherit the mask. Other libtest
    // threads may be waiting for their own children via SIGCHLD.
    let test = "invocation::tests::acquisition_error_boundaries::cli_and_napi_acquisition_release_locks_and_each_deadline_policy";
    let output = std::thread::spawn(move || {
        let mut mask = SigSet::empty();
        mask.add(Signal::SIGCHLD);
        mask.thread_block().unwrap();
        Command::new(std::env::current_exe().unwrap())
            .args(["--exact", test, "--nocapture"])
            .output()
            .unwrap()
    })
    .join()
    .unwrap();
    // An obsolete filter would also exit successfully with zero tests.
    assert!(
        output.status.success() && String::from_utf8_lossy(&output.stdout).contains(test),
        "{output:?}"
    );
}

fn poll_until<T>(
    mut remaining: impl FnMut() -> Duration,
    mut poll: impl FnMut() -> Option<T>,
) -> Option<T> {
    loop {
        let left = remaining();
        // The child may have exited during the last sleep.
        let status = poll();
        if status.is_some() || left.is_zero() {
            return status;
        }
        std::thread::sleep(left.min(Duration::from_millis(10)));
    }
}

#[test]
fn observes_exit_at_deadline() {
    assert_eq!(poll_until(|| Duration::ZERO, || Some(0)), Some(0));
    assert_eq!(poll_until(|| Duration::ZERO, || None::<i32>), None);
}
