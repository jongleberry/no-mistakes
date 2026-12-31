//! Batched in-process `tests plan` runs for fixture matrices.
//!
//! These helpers are for successful JSON plans whose assertions read only the
//! plan. CLI parsing, error exits, stderr, and non-JSON formats stay covered by
//! subprocess tests. Each case keeps its own label in every failure.

use clap::Parser;
use no_mistakes::tests::PlanArgs;
use rayon::prelude::*;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};

#[derive(Parser)]
struct PlanArgsOnly {
    #[command(flatten)]
    args: PlanArgs,
}

pub struct PlanCase {
    pub label: String,
    args: PlanArgs,
}

/// A successful framework plan with the full-suite threshold disabled, matching
/// the matrix CLI invocations this helper replaces.
pub fn json_case(
    label: String,
    root: &Path,
    runner: &str,
    config: Option<PathBuf>,
    changed_file: &str,
) -> PlanCase {
    let mut args = vec![
        "test-plan-batch".to_string(),
        runner.to_string(),
        "--root".to_string(),
        root.to_string_lossy().into_owned(),
    ];
    if let Some(config) = config {
        args.extend([
            "--config".to_string(),
            config.to_string_lossy().into_owned(),
        ]);
    }
    args.extend([
        "--changed-file".to_string(),
        changed_file.to_string(),
        "--format".to_string(),
        "json".to_string(),
    ]);
    let parsed = PlanArgsOnly::try_parse_from(args)
        .unwrap_or_else(|error| panic!("{label}: invalid batched test plan arguments: {error}"));
    PlanCase {
        label,
        args: parsed.args,
    }
}

/// Run independent plans on at most four worker threads. The in-process planner
/// output is the same serialized `TestPlan` the CLI writes for `--format json`.
pub fn run_json_cases(cases: &[PlanCase]) -> BTreeMap<String, Value> {
    assert!(
        !cases.is_empty(),
        "test plan matrix needs at least one case"
    );
    let labels = cases
        .iter()
        .map(|case| case.label.as_str())
        .collect::<BTreeSet<_>>();
    assert_eq!(
        labels.len(),
        cases.len(),
        "duplicate test plan matrix label"
    );
    super::parallel::worker_pool().install(|| {
        let results = cases
            .par_iter()
            .map(|case| {
                let result = catch_unwind(AssertUnwindSafe(|| {
                    no_mistakes_test_plan::plan::detailed_plan(&case.args)
                }));
                let plan = match result {
                    Ok(Ok(plan)) => plan,
                    Ok(Err(error)) => panic!("{}: batched test plan failed: {error:#}", case.label),
                    Err(payload) => panic!(
                        "{}: batched test plan panicked: {}",
                        case.label,
                        panic_message(payload)
                    ),
                };
                serde_json::to_value(plan).expect("test plan JSON")
            })
            .collect::<Vec<_>>();
        cases
            .iter()
            .map(|case| case.label.clone())
            .zip(results)
            .collect()
    })
}

fn panic_message(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(message) = payload.downcast_ref::<&str>() {
        (*message).to_string()
    } else if let Some(message) = payload.downcast_ref::<String>() {
        message.clone()
    } else {
        "unknown panic payload".to_string()
    }
}
