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
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
};

const BATCH_ENV: &str = "NO_MISTAKES_CHECK_JSON_BATCH";
const BATCH_BEGIN: &str = "NO_MISTAKES_CHECK_JSON_BATCH_BEGIN:";
const BATCH_END: &str = "NO_MISTAKES_CHECK_JSON_BATCH_END";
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
            .map(|case| BatchResult {
                label: case.label.clone(),
                output: run_in_process_bounded(case),
            })
            .collect::<Vec<_>>()
    })
    .expect("spawn snapshot batch analysis thread");
    let payload = serde_json::to_string(&results).expect("snapshot batch result JSON");
    println!("{BATCH_BEGIN}{}\n{payload}\n{BATCH_END}", payload.len());
}

fn run_in_process_bounded(case: &BatchCase) -> Value {
    let (done, wait) = mpsc::channel();
    let label = case.label.clone();
    let timeout = no_mistakes_invocation::InvocationOptions::default()
        .timeout
        .unwrap();
    std::thread::spawn(move || {
        if let Err(mpsc::RecvTimeoutError::Timeout) = wait.recv_timeout(timeout) {
            eprintln!(
                "batched snapshot case {label} hit the {}-second check deadline",
                timeout.as_secs()
            );
            std::process::exit(124);
        }
    });
    let output = run_in_process(case);
    let _ = done.send(());
    output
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
    let exit_code = i32::from(has_failures(&results));
    let mut value = serde_json::json!({"exitCode": exit_code, "report": report});
    normalize_value(&mut value, &root_variants(&case.root));
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo = manifest.ancestors().nth(2).unwrap_or(manifest);
    source_lines::add_source_lines(&mut value, &case.root, repo);
    sort_value(&mut value);
    value
}

fn has_failures(results: &no_mistakes_core::check_runner::CheckResults) -> bool {
    results.has_blocking_incomplete()
        || !results.react.is_empty()
        || !results.queues.is_empty()
        || !results.rules.is_empty()
        || !results.integration.is_empty()
        || !results.codebase.is_empty()
        || results.warnings.len() > results.analysis_warning_count
        || results
            .baseline_ratchet
            .as_ref()
            .is_some_and(|report| report.has_failures())
}

fn run_batched(cases: &[(&str, PathBuf, PathBuf)]) -> BTreeMap<(String, usize), Value> {
    let shard_count = snapshot_limiter().limit.min(cases.len()).max(1);
    let mut children = Vec::new();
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
            children.push((jobs, spawn_batch(jobs, shard_cases)));
        }
    }
    let mut outputs = BTreeMap::new();
    for (jobs, child) in children {
        let output = child
            .wait_with_output()
            .expect("wait for snapshot batch worker");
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
        stdout.len() >= payload_end + BATCH_END.len() + 1,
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
