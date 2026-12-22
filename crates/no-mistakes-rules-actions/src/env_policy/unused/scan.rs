use super::{expressions, mapping_key, python, shell, ScopeScan, TrackedFiles};
use crate::workflow_script_paths::scripts::{scan_run_all, ScriptHitKind, WorkingDir};
use serde_yaml::{Mapping, Value};
use std::path::Path;

mod files;
mod runtime;
use runtime::{run_shell, working_dir, RunShell};

pub(crate) fn scan_scope(owner: &Mapping, root: &Value, host: &dyn TrackedFiles) -> ScopeScan {
    let mut scan = ScopeScan::default();
    for (_, value) in owner {
        scan_expressions(value, &mut scan);
    }
    scan_runs(owner, root, host, &mut scan, 0);
    scan
}

pub(super) fn scan_expressions(value: &Value, scan: &mut ScopeScan) {
    match value {
        Value::String(text) => {
            let (names, unknown) = expressions::env_reads(text);
            for name in names {
                scan.reader(name);
            }
            if unknown {
                scan.hide("uses a dynamic or whole `env` expression, so environment readers cannot be proven absent");
            }
        }
        Value::Sequence(items) => {
            for item in items {
                scan_expressions(item, scan);
            }
        }
        Value::Mapping(mapping) => {
            for (_, value) in mapping {
                scan_expressions(value, scan);
            }
        }
        _ => {}
    }
}

fn scan_runs(
    owner: &Mapping,
    root: &Value,
    host: &dyn TrackedFiles,
    scan: &mut ScopeScan,
    depth: usize,
) {
    if depth >= 5 {
        scan.hide("nested actions or reusable workflows exceed the analysis depth limit");
        return;
    }
    let workflow_defaults = root
        .as_mapping()
        .and_then(|map| mapping_key(map, "defaults"));
    for step in steps_in(owner) {
        scan_step(step, workflow_defaults, host, scan, depth);
    }
    for value in owner.values() {
        scan_nested_uses(value, host, scan, depth);
    }
}

fn steps_in(owner: &Mapping) -> Vec<&Mapping> {
    let mut out = Vec::new();
    if owner.contains_key("run") {
        out.push(owner);
    }
    if let Some(jobs) = mapping_key(owner, "jobs").and_then(Value::as_mapping) {
        for job in jobs.values().filter_map(Value::as_mapping) {
            if let Some(steps) = mapping_key(job, "steps").and_then(Value::as_sequence) {
                out.extend(steps.iter().filter_map(Value::as_mapping));
            }
        }
    }
    if let Some(steps) = mapping_key(owner, "steps").and_then(Value::as_sequence) {
        out.extend(steps.iter().filter_map(Value::as_mapping));
    }
    if let Some(steps) = mapping_key(owner, "runs")
        .and_then(Value::as_mapping)
        .and_then(|runs| mapping_key(runs, "steps"))
        .and_then(Value::as_sequence)
    {
        out.extend(steps.iter().filter_map(Value::as_mapping));
    }
    out
}

fn scan_step(
    step: &Mapping,
    workflow_defaults: Option<&Value>,
    host: &dyn TrackedFiles,
    scan: &mut ScopeScan,
    depth: usize,
) {
    let Some(script) = mapping_key(step, "run").and_then(Value::as_str) else {
        return;
    };
    let shell = scalar(step, "shell")
        .or_else(|| default_value(workflow_defaults, "shell"))
        .map(str::to_string);
    match run_shell(shell.as_deref()) {
        RunShell::Posix => shell::scan_posix_script(script, scan),
        RunShell::PowerShell => {
            shell::scan_powershell_script(script, scan);
            shell::scan_invocations(script, scan);
        }
        RunShell::Default => {
            shell::scan_posix_script(script, scan);
            shell::scan_powershell_script(script, scan);
        }
        RunShell::Python => python::scan_source(script, scan),
        RunShell::Opaque(name) => scan.hide(format!(
            "uses shell `{name}`, whose environment-read syntax this check does not parse"
        )),
    }
    let dir = scalar(step, "working-directory")
        .or_else(|| default_value(workflow_defaults, "working-directory"))
        .map(working_dir)
        .unwrap_or(WorkingDir::Known(String::new()));
    if matches!(run_shell(shell.as_deref()), RunShell::PowerShell) {
        return;
    }
    for hit in scan_run_all(script, shell.as_deref(), dir) {
        match hit.kind {
            ScriptHitKind::Invocation { path, dir, .. } => {
                files::scan_file(&path, host, scan, depth + 1, &dir);
            }
            ScriptHitKind::Unanalyzable { detail, .. } => scan.hide(detail),
        }
    }
}

fn scan_nested_uses(value: &Value, host: &dyn TrackedFiles, scan: &mut ScopeScan, depth: usize) {
    match value {
        Value::Mapping(mapping) => {
            if let Some(uses) = mapping_key(mapping, "uses").and_then(Value::as_str) {
                files::scan_uses(uses, host, scan, depth);
            }
            for child in mapping.values() {
                scan_nested_uses(child, host, scan, depth);
            }
        }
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

fn default_value<'a>(defaults: Option<&'a Value>, key: &str) -> Option<&'a str> {
    defaults?
        .as_mapping()
        .and_then(|map| mapping_key(map, "run"))
        .and_then(Value::as_mapping)
        .and_then(|run| scalar(run, key))
}

pub(crate) fn scan_js(path: &str, source: &str, scan: &mut ScopeScan) {
    let reads = no_mistakes_ts_facts::env_reads::collect(Path::new(path), source);
    if reads.unparseable {
        scan.hide(format!("tracked file `{path}` cannot be parsed, so environment readers cannot be proven absent"));
    }
    for name in reads.names {
        scan.reader(name);
    }
    if reads.unknown {
        scan.hide(format!(
            "tracked file `{path}` uses dynamic or whole-process environment access"
        ));
    }
}

pub(crate) fn scan_python(source: &str, scan: &mut ScopeScan) {
    python::scan_source(source, scan);
}
