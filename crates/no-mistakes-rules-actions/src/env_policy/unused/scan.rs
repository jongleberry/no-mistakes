use super::{expressions, mapping_key, python, shell, ScopeScan, TrackedFiles};
use crate::run_scripts::{assume_bourne, is_bourne_step, run_default};
use crate::workflow_script_paths::scripts::{scan_run_all, ScriptHitKind, WorkingDir};
use serde_yaml::{Mapping, Value};

mod files;
mod js;
mod runner;
mod runtime;
use runner::scan_default_shell;
use runtime::{run_shell, working_dir, RunShell};

pub(crate) fn scan_scope(
    owner: &Mapping,
    root: &Value,
    host: &dyn TrackedFiles,
    job: Option<&Mapping>,
) -> ScopeScan {
    let mut scan = ScopeScan::default();
    expressions::scan_mapping(owner, &mut scan);
    scan_runs(owner, root, host, &mut scan, 0, job);
    scan
}

fn scan_runs(
    owner: &Mapping,
    root: &Value,
    host: &dyn TrackedFiles,
    scan: &mut ScopeScan,
    depth: usize,
    job_fallback: Option<&Mapping>,
) {
    if depth >= 5 {
        scan.hide("nested actions or reusable workflows exceed the analysis depth limit");
        return;
    }
    let fallback = if depth == 0 { job_fallback } else { None };
    for (job, step) in steps_in(owner) {
        scan_step(step, job.or(fallback), root, host, scan, depth);
    }
    scan_uses_in(owner, host, scan, depth);
}

fn steps_in(owner: &Mapping) -> Vec<(Option<&Mapping>, &Mapping)> {
    let mut out = Vec::new();
    if owner.contains_key("run") {
        out.push((None, owner));
    }
    if let Some(jobs) = mapping_key(owner, "jobs").and_then(Value::as_mapping) {
        for job in jobs.values().filter_map(Value::as_mapping) {
            if let Some(steps) = mapping_key(job, "steps").and_then(Value::as_sequence) {
                out.extend(
                    steps
                        .iter()
                        .filter_map(Value::as_mapping)
                        .map(|step| (Some(job), step)),
                );
            }
        }
    }
    if let Some(steps) = mapping_key(owner, "steps").and_then(Value::as_sequence) {
        out.extend(
            steps
                .iter()
                .filter_map(Value::as_mapping)
                .map(|step| (Some(owner), step)),
        );
    }
    if let Some(steps) = mapping_key(owner, "runs")
        .and_then(Value::as_mapping)
        .and_then(|runs| mapping_key(runs, "steps"))
        .and_then(Value::as_sequence)
    {
        out.extend(
            steps
                .iter()
                .filter_map(Value::as_mapping)
                .map(|step| (None, step)),
        );
    }
    out
}

fn default_str<'a>(owner: Option<&'a Mapping>, key: &str) -> Option<&'a str> {
    run_default(owner?, key).and_then(Value::as_str)
}

fn scan_step(
    step: &Mapping,
    job: Option<&Mapping>,
    root: &Value,
    host: &dyn TrackedFiles,
    scan: &mut ScopeScan,
    depth: usize,
) {
    let Some(script) = mapping_key(step, "run").and_then(Value::as_str) else {
        return;
    };
    let root_mapping = root.as_mapping();
    let shell = scalar(step, "shell")
        .or_else(|| default_str(job, "shell"))
        .or_else(|| default_str(root_mapping, "shell"))
        .map(str::to_string);
    let bourne = is_bourne_step(shell.as_deref(), job.is_none_or(assume_bourne));
    scan.literal_backslash = !bourne;
    let powershell = match run_shell(shell.as_deref()) {
        RunShell::Posix => {
            shell::scan_posix_script(script, scan);
            false
        }
        RunShell::PowerShell => {
            shell::scan_powershell_script(script, scan);
            shell::scan_invocations(script, scan);
            true
        }
        RunShell::Default => scan_default_shell(script, job, scan),
        RunShell::Python => {
            python::scan_source(script, scan);
            false
        }
        RunShell::Opaque(name) => {
            scan.hide(format!(
                "uses shell `{name}`, whose environment-read syntax this check does not parse"
            ));
            false
        }
    };
    // The files that the step invokes say their own shell.
    scan.literal_backslash = false;
    let dir = scalar(step, "working-directory")
        .or_else(|| default_str(job, "working-directory"))
        .or_else(|| default_str(root_mapping, "working-directory"))
        .map(working_dir)
        .unwrap_or(WorkingDir::Known(String::new()));
    if powershell {
        return;
    }
    for hit in scan_run_all(script, shell.as_deref(), dir, bourne) {
        match hit.kind {
            ScriptHitKind::Invocation { path, dir, .. } => {
                files::scan_file(&path, host, scan, depth + 1, &dir);
            }
            ScriptHitKind::Unanalyzable { detail, .. } => scan.hide(detail),
        }
    }
}

/// The mapping's own `uses:` and every nested one.
fn scan_uses_in(mapping: &Mapping, host: &dyn TrackedFiles, scan: &mut ScopeScan, depth: usize) {
    if let Some(uses) = mapping_key(mapping, "uses").and_then(Value::as_str) {
        files::scan_uses(uses, host, scan, depth);
    }
    for child in mapping.values() {
        scan_nested_uses(child, host, scan, depth);
    }
}

fn scan_nested_uses(value: &Value, host: &dyn TrackedFiles, scan: &mut ScopeScan, depth: usize) {
    match value {
        Value::Mapping(mapping) => scan_uses_in(mapping, host, scan, depth),
        Value::Sequence(items) => {
            for item in items {
                scan_nested_uses(item, host, scan, depth);
            }
        }
        _ => {}
    }
}

fn scalar<'a>(mapping: &'a Mapping, key: &str) -> Option<&'a str> {
    mapping_key(mapping, key).and_then(Value::as_str)
}

pub(super) use super::expressions::scan_expressions;

pub(crate) use js::scan_js;

pub(crate) fn scan_python(source: &str, scan: &mut ScopeScan) {
    python::scan_source(source, scan);
}
