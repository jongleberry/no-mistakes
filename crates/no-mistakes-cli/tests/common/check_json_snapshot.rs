//! Normalized `check --format json` snapshots.
//!
//! Absolute paths, temp directories, process ids, timings, OS not-found text,
//! and CR line endings are rewritten before the snapshot is stored. A path the
//! CLI already made relative stays relative; an absolute path under the same
//! root loses its `<root>/` prefix so Windows matches that form. Paths outside
//! the fixture root and inside the checkout become `<repo>`. Arrays are sorted
//! so `--jobs` cannot change the committed file. Each finding with a file and
//! line also gets `sourceLine`, the trimmed text of that fixture line, so a
//! finding on the wrong line shows up in a snapshot diff. A stale baseline finding
//! whose line does not name its entry fails the helper. A CLI child passes
//! `--lock-timeout 0` and waits for the machine-wide invocation lock. A report
//! whose `error.exitCode` is 75 fails the helper: a lock timeout is not a
//! snapshot difference. The batched helper keeps one harness child process per
//! shard and job count, then makes the same check as a library call; it covers
//! successful checks without extra CLI arguments or environment. The redaction
//! tokens are part
//! of the contract: dropping them would make Linux, macOS, and Windows
//! snapshots diverge.

#[path = "../../../no-mistakes/tests/common/check_json_source_lines.rs"]
pub mod source_lines;

use serde_json::Value;
use std::path::PathBuf;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
#[path = "../../../no-mistakes/tests/common/check_json_normalize.rs"]
pub mod check_json_normalize;
pub use check_json_normalize::normalize_report;
#[cfg(test)]
use check_json_normalize::repo_roots;
use check_json_normalize::sort_value;

#[path = "check_json_snapshot_path.rs"]
mod paths;
#[path = "check_json_runtime.rs"]
pub(crate) mod runtime;
#[path = "check_json_stale_rows.rs"]
mod stale_rows;
use runtime::{assert_job_parity, run_normalized, snapshot_limiter};
#[cfg(test)]
#[path = "check_json_snapshot_tests.rs"]
mod tests;

/// An empty configuration path selects automatic discovery, including fragments.
pub fn assert_saved_fixture(name: &str, cases: &[(&str, PathBuf, PathBuf)]) {
    assert_saved_fixture_with_env(name, cases, &[]);
}

/// Return the normalized reports already checked at both job counts.
pub fn assert_saved_fixture_report(
    name: &str,
    cases: &[(&str, PathBuf, PathBuf)],
    envs: &[(&str, &str)],
    args: &[&str],
) -> Value {
    assert_saved_fixture_checked(name, cases, envs, false, args, &mut |_| {})
}

/// Like `assert_saved_fixture`, with extra environment for the child only
/// (for example an empty `PATH` so an external tool is deterministically absent).
pub fn assert_saved_fixture_with_env(
    name: &str,
    cases: &[(&str, PathBuf, PathBuf)],
    envs: &[(&str, &str)],
) {
    assert_saved_fixture_with_env_and_args(name, cases, envs, &[]);
}

pub fn assert_saved_fixture_with_env_and_args(
    name: &str,
    cases: &[(&str, PathBuf, PathBuf)],
    envs: &[(&str, &str)],
    args: &[&str],
) {
    assert_saved_fixture_report(name, cases, envs, args);
}

pub fn assert_saved_fixture_checked(
    name: &str,
    cases: &[(&str, PathBuf, PathBuf)],
    envs: &[(&str, &str)],
    clean: bool,
    args: &[&str],
    prepare: &mut dyn FnMut(&mut Value),
) -> Value {
    let total_runs = cases.len() * 2;
    let next_task = AtomicUsize::new(0);
    let outputs: Vec<Mutex<Option<Value>>> = (0..total_runs).map(|_| Mutex::new(None)).collect();
    let workers = snapshot_limiter().limit.min(total_runs).max(1);
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                let task = next_task.fetch_add(1, Ordering::Relaxed);
                if task >= total_runs {
                    break;
                }
                let (_, root, config) = &cases[task / 2];
                let jobs = (task % 2) + 1;
                let value = {
                    let _permit = snapshot_limiter().acquire();
                    run_normalized(root, config, jobs, envs, args)
                };
                *outputs[task].lock().unwrap_or_else(|e| e.into_inner()) = Some(value);
            });
        }
    });
    let mut outputs = outputs.into_iter();
    finish_snapshot(name, cases, clean, prepare, |_| {
        let jobs_one = outputs
            .next()
            .unwrap()
            .into_inner()
            .unwrap_or_else(|e| e.into_inner())
            .unwrap();
        let jobs_two = outputs
            .next()
            .unwrap()
            .into_inner()
            .unwrap_or_else(|e| e.into_inner())
            .unwrap();
        (jobs_one, jobs_two)
    })
}

pub(crate) fn finish_snapshot(
    name: &str,
    cases: &[(&str, PathBuf, PathBuf)],
    clean: bool,
    prepare: &mut dyn FnMut(&mut Value),
    mut pair_at: impl FnMut(usize) -> (Value, Value),
) -> Value {
    let mut document = serde_json::Map::new();
    for (index, (label, _, _)) in cases.iter().enumerate() {
        let (jobs_one, jobs_two) = pair_at(index);
        assert_job_parity(label, &jobs_one, &jobs_two);
        stale_rows::assert_stale_rows(label, &jobs_one);
        if clean {
            assert_eq!(jobs_one["exitCode"], 0, "{label} must be clean: {jobs_one}");
            for category in [
                "rules",
                "codebase",
                "integration",
                "queues",
                "react",
                "advisories",
                "warnings",
            ] {
                assert!(
                    jobs_one["report"][category]
                        .as_array()
                        .is_some_and(Vec::is_empty),
                    "{label} must have no {category}: {jobs_one}"
                );
            }
        }
        document.insert((*label).to_string(), jobs_one);
    }
    let mut value = Value::Object(document);
    sort_value(&mut value);
    prepare(&mut value);
    sort_value(&mut value);
    let pretty = format!("{}\n", serde_json::to_string_pretty(&value).unwrap());
    let snapshot_path = paths::snapshot_path(name);
    insta::with_settings!({
        snapshot_path => snapshot_path,
        prepend_module_to_snapshot => false,
        omit_expression => true,
    }, {
        insta::assert_snapshot!(name, pretty);
    });
    value
}

pub fn rules_path(rule: &str, kind: &str, name: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules")
            .join(rule)
            .join(kind)
            .join(name),
    )
}
