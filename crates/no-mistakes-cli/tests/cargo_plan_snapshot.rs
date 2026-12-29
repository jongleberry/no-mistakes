// no-mistakes-disable-file test-correspondence: CLI subprocess exercises the compiled binary
//! The plan for each changed file of every saved Cargo workspace, so that a
//! planner change shows every command and reason it moves.
use rayon::prelude::*;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

fn changed_files(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            changed_files(&path, files);
        } else if path.extension().is_some_and(|e| e == "rs") || path.ends_with("Cargo.toml") {
            files.push(path);
        }
    }
}

fn plan(root: &Path, changed: &str) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .env("CARGO_HOME", root.join(".no-cargo-home"))
        .args(["tests", "plan", "cargo", "--full-suite-threshold=off", "--format", "json", "--root"])
        .arg(root)
        .args(["--changed-file", changed])
        .output()
        .unwrap();
    if !output.status.success() {
        return format!("  exit {:?}\n", output.status.code());
    }
    let plan: Value = serde_json::from_slice(&output.stdout).unwrap();
    let mut lines: Vec<_> = plan["execution_targets"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|target| {
            let args = target["runner_args"].as_array().unwrap();
            let args: Vec<_> = args.iter().filter_map(Value::as_str).collect();
            format!("  {}\n", args.join(" "))
        })
        .collect();
    lines.sort();
    if let Some(reason) = plan["fallback_reason"].as_str() {
        lines.push(format!("  reason: {reason}\n"));
    }
    lines.concat()
}

#[test]
fn every_saved_cargo_workspace_plans_as_recorded() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/test-plan/cargo-workspace-plan");
    let mut jobs = Vec::new();
    for entry in std::fs::read_dir(&base).unwrap() {
        let root = entry.unwrap().path();
        if root.join("Cargo.toml").is_file() {
            let mut files = Vec::new();
            changed_files(&root, &mut files);
            for file in files {
                let changed = file.strip_prefix(&root).unwrap().to_str().unwrap();
                jobs.push((root.clone(), changed.replace('\\', "/")));
            }
        }
    }
    jobs.sort();
    let report: Vec<_> = jobs
        .par_iter()
        .map(|(root, changed)| {
            let fixture = root.file_name().unwrap().to_str().unwrap();
            format!("{fixture} {changed}\n{}", plan(root, changed))
        })
        .collect();
    insta::assert_snapshot!(report.concat());
}
