use super::check_json_snapshot::{
    check_json_normalize::{normalize_value, root_variants, sort_value},
    finish_snapshot,
    runtime::snapshot_limiter,
    source_lines,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    io::{ErrorKind, Read, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStderr, Command, ExitStatus, Output, Stdio},
    sync::{mpsc, Mutex},
    thread::{self, JoinHandle},
    time::Duration,
};

const BATCH_ENV: &str = "NO_MISTAKES_CHECK_JSON_BATCH";
const BATCH_BEGIN: &str = "NO_MISTAKES_CHECK_JSON_BATCH_BEGIN:";
const BATCH_END: &str = "NO_MISTAKES_CHECK_JSON_BATCH_END";
const CASE_BEGIN: &str = "NO_MISTAKES_CHECK_JSON_BATCH_CASE_BEGIN:";
const CASE_END: &str = "NO_MISTAKES_CHECK_JSON_BATCH_CASE_END:";
const WORKER_TEST: &str = "check_json_snapshot_batch_worker";

#[derive(Serialize, Deserialize)]
struct BatchCase {
    label: String,
    root: PathBuf,
    config: PathBuf,
}

#[derive(Serialize, Deserialize)]
struct BatchRequest {
    jobs: usize,
    cases: Vec<BatchCase>,
}

#[derive(Serialize, Deserialize)]
struct BatchResult {
    label: String,
    output: Value,
}

/// Run successful check cases in a few harness child processes, preserving one
/// process-wide Rayon pool per shard and job count without paying one CLI
/// process launch per case. CLI error exits need the subprocess helper.
pub(crate) fn batch_worker_impl() {
    if std::env::var_os(BATCH_ENV).is_none() {
        return;
    }
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .expect("read snapshot batch request");
    let request: BatchRequest = serde_json::from_str(&input).expect("snapshot batch request JSON");
    no_mistakes::cli::init_rayon_threads(no_mistakes::cli::JobsArg { jobs: request.jobs })
        .expect("initialize snapshot batch Rayon pool");
    let results = no_mistakes_invocation::stack::run_with_analysis_stack(|| {
        request
            .cases
            .iter()
            .map(|case| {
                eprintln!("{CASE_BEGIN}{}", case.label);
                let output = run_in_process(case);
                eprintln!("{CASE_END}{}", case.label);
                BatchResult {
                    label: case.label.clone(),
                    output,
                }
            })
            .collect::<Vec<_>>()
    })
    .expect("spawn snapshot batch analysis thread");
    let payload = serde_json::to_string(&results).expect("snapshot batch result JSON");
    println!("{BATCH_BEGIN}{}\n{payload}\n{BATCH_END}", payload.len());
}

fn run_in_process(case: &BatchCase) -> Value {
    std::env::set_current_dir(&case.root).expect("enter snapshot fixture root");
    let config = (!case.config.as_os_str().is_empty()).then(|| case.config.clone());
    let results = no_mistakes_core::check_runner::run_all_with_evidence(
        case.root.clone(),
        config,
        None,
        false,
        false,
    )
    .unwrap_or_else(|error| {
        panic!(
            "batched snapshot case {} must complete; use the CLI subprocess helper for error exits: {error:#}",
            case.label
        )
    });
    let report = no_mistakes_core::check_runner::json_value(&results);
    let exit_code = i32::from(no_mistakes_core::check_runner::has_failures(&results));
    let mut value = serde_json::json!({"exitCode": exit_code, "report": report});
    normalize_value(&mut value, &root_variants(&case.root));
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo = manifest.ancestors().nth(2).unwrap_or(manifest);
    source_lines::add_source_lines(&mut value, &case.root, repo);
    sort_value(&mut value);
    value
}

fn run_batched(cases: &[(&str, PathBuf, PathBuf)]) -> BTreeMap<(String, usize), Value> {
    let shard_count = snapshot_limiter().limit.min(cases.len()).max(1);
    let timeout = no_mistakes_invocation::InvocationOptions::default()
        .timeout
        .unwrap();
    let total_runs = shard_count * 2;
    let run_outputs: Vec<Mutex<Option<(usize, Output)>>> =
        (0..total_runs).map(|_| Mutex::new(None)).collect();
    thread::scope(|scope| {
        let mut run_index = 0;
        for jobs in [1, 2] {
            for shard in 0..shard_count {
                let shard_cases = cases
                    .iter()
                    .enumerate()
                    .filter(|(index, _)| index % shard_count == shard)
                    .map(|(_, (label, root, config))| BatchCase {
                        label: (*label).to_string(),
                        root: root.clone(),
                        config: config.clone(),
                    })
                    .collect::<Vec<_>>();
                let run_output = &run_outputs[run_index];
                scope.spawn(move || {
                    let output = {
                        let _permit = snapshot_limiter().acquire();
                        wait_batch(spawn_batch(jobs, shard_cases), jobs, timeout)
                    };
                    *run_output
                        .lock()
                        .unwrap_or_else(|error| error.into_inner()) = Some((jobs, output));
                });
                run_index += 1;
            }
        }
    });
    let mut outputs = BTreeMap::new();
    for run_output in run_outputs {
        let (jobs, output) = run_output
            .into_inner()
            .unwrap_or_else(|error| error.into_inner())
            .expect("snapshot batch scoped worker output");
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            output.status.success(),
            "snapshot batch worker failed at --jobs {jobs}\nstdout: {stdout}\nstderr: {stderr}"
        );
        for result in parse_batch_results(&stdout, jobs, &stderr) {
            let previous = outputs.insert((result.label, jobs), result.output);
            assert!(previous.is_none(), "duplicate snapshot batch label");
        }
    }
    outputs
}

fn pipe_reader(mut pipe: impl Read + Send + 'static) -> JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        pipe.read_to_end(&mut bytes)
            .expect("read snapshot batch stdout");
        bytes
    })
}

fn scan_stderr_chunk(pending: &mut String, chunk: &[u8], progress: &mpsc::Sender<String>) {
    pending.push_str(&String::from_utf8_lossy(chunk));
    while let Some(end) = pending.find('\n') {
        let line: String = pending.drain(..=end).collect();
        let line = line.trim_end_matches('\n').trim_end_matches('\r');
        if line.starts_with(CASE_BEGIN) || line.starts_with(CASE_END) {
            let _ = progress.send(line.to_string());
        }
    }
}

fn stderr_reader(mut pipe: ChildStderr, progress: mpsc::Sender<String>) -> JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let mut pending = String::new();
        let mut buffer = [0; 8192];
        loop {
            match pipe.read(&mut buffer) {
                Ok(0) => break,
                Ok(count) => {
                    let chunk = &buffer[..count];
                    bytes.extend_from_slice(chunk);
                    scan_stderr_chunk(&mut pending, chunk, &progress);
                }
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) => panic!("read snapshot batch stderr: {error}"),
            }
        }
        bytes
    })
}

fn finish_batch(
    status: ExitStatus,
    stdout: JoinHandle<Vec<u8>>,
    stderr: JoinHandle<Vec<u8>>,
) -> Output {
    Output {
        status,
        stdout: stdout.join().expect("join snapshot batch stdout reader"),
        stderr: stderr.join().expect("join snapshot batch stderr reader"),
    }
}

fn wait_batch(mut child: Child, jobs: usize, timeout: Duration) -> Output {
    let stdout = pipe_reader(child.stdout.take().expect("snapshot batch stdout"));
    let (progress, case_events) = mpsc::channel();
    let stderr = stderr_reader(
        child.stderr.take().expect("snapshot batch stderr"),
        progress,
    );
    let mut current_case: Option<String> = None;
    let status = loop {
        match case_events.recv_timeout(timeout) {
            Ok(line) => {
                if let Some(label) = line.strip_prefix(CASE_BEGIN) {
                    current_case = Some(label.to_string());
                } else if line.starts_with(CASE_END) {
                    current_case = None;
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if let Some(status) = child.try_wait().expect("wait for snapshot batch worker") {
                    break status;
                }
                let case = current_case
                    .clone()
                    .unwrap_or_else(|| "before the first case".to_string());
                let _ = child.kill();
                let status = child.wait().expect("reap killed snapshot batch worker");
                let output = finish_batch(status, stdout, stderr);
                let batch_stdout = String::from_utf8_lossy(&output.stdout);
                let batch_stderr = String::from_utf8_lossy(&output.stderr);
                panic!(
                    "snapshot batch worker timed out at --jobs {jobs} while running case {case}; killed the worker after the {}-second check deadline\nstdout: {batch_stdout}\nstderr: {batch_stderr}",
                    timeout.as_secs()
                );
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                break child.wait().expect("wait for snapshot batch worker");
            }
        }
    };
    finish_batch(status, stdout, stderr)
}

fn spawn_batch(jobs: usize, cases: Vec<BatchCase>) -> std::process::Child {
    let request = serde_json::to_vec(&BatchRequest { jobs, cases })
        .expect("serialize snapshot batch request");
    let mut child = Command::new(std::env::current_exe().expect("current test binary"))
        .arg(WORKER_TEST)
        .args(["--exact", "--ignored", "--nocapture", "--test-threads=1"])
        .env(BATCH_ENV, "1")
        .env(
            "CARGO_BIN_EXE_no-mistakes",
            env!("CARGO_BIN_EXE_no-mistakes"),
        )
        .env_remove("RAYON_NUM_THREADS")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn snapshot batch worker");
    child
        .stdin
        .as_mut()
        .expect("snapshot batch stdin")
        .write_all(&request)
        .expect("write snapshot batch request");
    drop(child.stdin.take());
    child
}

fn parse_batch_results(stdout: &str, jobs: usize, stderr: &str) -> Vec<BatchResult> {
    let Some(begin) = stdout.find(BATCH_BEGIN) else {
        panic!("snapshot batch worker missing result at --jobs {jobs}\nstdout: {stdout}\nstderr: {stderr}")
    };
    let length_start = begin + BATCH_BEGIN.len();
    let Some(length_end) = stdout[length_start..].find('\n') else {
        panic!("snapshot batch worker truncated length at --jobs {jobs}\nstdout: {stdout}")
    };
    let length_end = length_start + length_end;
    let length = stdout[length_start..length_end]
        .parse::<usize>()
        .expect("snapshot batch result length");
    let payload_start = length_end + 1;
    let payload_end = payload_start + length;
    assert!(
        stdout.len() > payload_end + BATCH_END.len(),
        "snapshot batch worker truncated payload at --jobs {jobs}\nstdout: {stdout}"
    );
    serde_json::from_str(&stdout[payload_start..payload_end]).expect("snapshot batch result JSON")
}


/// Like the subprocess snapshot helper, but batches successful in-process checks inside
/// a few harness child processes. Use the CLI subprocess helper for cases that
/// need extra arguments, environment, or a CLI error exit.
pub(crate) fn assert_saved_fixture_batched(name: &str, cases: &[(&str, PathBuf, PathBuf)]) {
    assert_saved_fixture_batched_report(name, cases);
}

/// Return normalized reports produced by the batched in-process helper.
pub(crate) fn assert_saved_fixture_batched_report(
    name: &str,
    cases: &[(&str, PathBuf, PathBuf)],
) -> Value {
    let mut outputs = run_batched(cases);
    finish_snapshot(name, cases, false, &mut |_| {}, |index| {
        let label = cases[index].0.to_string();
        let jobs_one = outputs
            .remove(&(label.clone(), 1))
            .unwrap_or_else(|| panic!("missing batched jobs 1 output for {label}"));
        let jobs_two = outputs
            .remove(&(label, 2))
            .unwrap_or_else(|| panic!("missing batched jobs 2 output"));
        (jobs_one, jobs_two)
    })
}
