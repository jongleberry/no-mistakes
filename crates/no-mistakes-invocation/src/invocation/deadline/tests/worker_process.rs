use std::io::Read;
use std::process::{Command, Stdio};
use std::thread::JoinHandle;
use std::time::Duration;
use wait_timeout::ChildExt;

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
    let status = child
        .wait_timeout(Duration::from_secs(10))
        .expect("wait for isolated test process");
    let Some(status) = status else {
        // A child that already exited means the parent lost its SIGCHLD wakeup;
        // a child still running means the test body is stuck.
        let child_state = match child.try_wait() {
            Ok(Some(status)) => format!("had already exited with {status}"),
            Ok(None) => "was still running".to_string(),
            Err(error) => format!("could not be polled: {error}"),
        };
        let _ = child.kill();
        let _ = child.wait();
        panic!(
            "isolated test process exceeded its 10 second bound: {test_name}; the child {child_state}\nstdout:\n{}\nstderr:\n{}",
            collected(stdout),
            collected(stderr)
        );
    };
    let stdout = collected(stdout);
    let stderr = collected(stderr);
    assert!(
        status.success(),
        "isolated test process failed: {test_name}\nstdout:\n{stdout}\nstderr:\n{stderr}"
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
