use super::{
    check_json_normalize::{normalize_value, root_variants, sort_value},
    source_lines,
};
use serde_json::Value;
use std::{
    path::Path,
    process::Command,
    sync::{Condvar, Mutex, OnceLock},
};
pub(super) struct ProcessPermit;

pub(super) struct ConcurrencyLimiter {
    active: Mutex<usize>,
    ready: Condvar,
    pub(super) limit: usize,
}

impl ConcurrencyLimiter {
    fn new() -> Self {
        let limit = std::thread::available_parallelism()
            .map_or(2, usize::from)
            .clamp(2, 4);
        Self {
            active: Mutex::new(0),
            ready: Condvar::new(),
            limit,
        }
    }

    pub(super) fn acquire(&self) -> ProcessPermit {
        let mut active = self.active.lock().unwrap_or_else(|e| e.into_inner());
        while *active >= self.limit {
            active = self.ready.wait(active).unwrap_or_else(|e| e.into_inner());
        }
        *active += 1;
        ProcessPermit
    }

    fn release(&self) {
        let mut active = self.active.lock().unwrap_or_else(|e| e.into_inner());
        *active -= 1;
        self.ready.notify_one();
    }
}

impl Drop for ProcessPermit {
    fn drop(&mut self) {
        snapshot_limiter().release();
    }
}

pub(super) fn snapshot_limiter() -> &'static ConcurrencyLimiter {
    static LIMITER: OnceLock<ConcurrencyLimiter> = OnceLock::new();
    LIMITER.get_or_init(ConcurrencyLimiter::new)
}

pub(super) fn assert_job_parity(label: &str, jobs_one: &Value, jobs_two: &Value) {
    for (jobs, output) in [(1, jobs_one), (2, jobs_two)] {
        let error = &output["report"]["error"];
        if output["exitCode"] == 124 || error["exitCode"] == 124 {
            let message = error["message"].as_str().unwrap_or("command timed out");
            panic!("{label} hit the check deadline at --jobs {jobs} (exit 124): {message}");
        }
    }
    assert_eq!(
        jobs_one, jobs_two,
        "{label} changed between --jobs 1 and --jobs 2"
    );
}

pub(super) fn run_normalized(
    root: &Path,
    config: &Path,
    jobs: usize,
    envs: &[(&str, &str)],
    args: &[&str],
) -> Value {
    let jobs_arg = jobs.to_string();
    let mut command = Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
    command
        .current_dir(root)
        .env(
            "CARGO_BIN_EXE_no-mistakes",
            env!("CARGO_BIN_EXE_no-mistakes"),
        )
        .env_remove("RAYON_NUM_THREADS")
        .envs(envs.iter().copied())
        .args(snapshot_command_args(&jobs_arg))
        .arg(root)
        .args(args);
    if !config.as_os_str().is_empty() {
        command.arg("--config").arg(config);
    }
    let output = command
        .args(["--format", "json"])
        .output()
        .unwrap_or_else(|error| panic!("run check: {error}"));
    let stdout = String::from_utf8_lossy(&output.stdout);
    let exit_code = output.status.code().unwrap_or(-1);
    reject_lock_timeout(&stdout, exit_code, root, jobs);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let mut value = if exit_code == 124 {
        let report = serde_json::from_str::<Value>(&stdout).unwrap_or(Value::Null);
        serde_json::json!({"exitCode": exit_code, "report": report})
    } else if exit_code == 2 && stdout.is_empty() {
        serde_json::json!({"exitCode": exit_code, "stderr": stderr})
    } else {
        let report = serde_json::from_str::<Value>(&stdout).unwrap_or_else(|error| {
            panic!("check JSON ({error}), exit {exit_code}\nstdout: {stdout}\nstderr: {stderr}")
        });
        serde_json::json!({"exitCode": exit_code, "report": report})
    };
    normalize_value(&mut value, &root_variants(root));
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo = manifest.ancestors().nth(2).unwrap_or(manifest);
    source_lines::add_source_lines(&mut value, root, repo);
    sort_value(&mut value);
    value
}

pub(super) fn snapshot_command_args(jobs: &str) -> Vec<&str> {
    vec!["--lock-timeout", "0", "--jobs", jobs, "check", "--root"]
}

pub(super) fn reject_lock_timeout(stdout: &str, exit_code: i32, root: &Path, jobs: usize) {
    let reported = serde_json::from_str::<Value>(stdout)
        .ok()
        .and_then(|value| value["error"]["exitCode"].as_i64());
    if exit_code == 75 || reported == Some(75) {
        panic!(
            "invocation lock timed out (exit 75) for {} at --jobs {jobs}; this is not a snapshot difference\n{stdout}",
            root.display()
        );
    }
}
