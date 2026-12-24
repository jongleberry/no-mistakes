//! The shell and working directory a step's `run` uses.

use serde_yaml::{Mapping, Value};

pub(super) struct RunDefaults<'a> {
    pub(super) shell: Option<&'a str>,
    pub(super) workdir: Option<&'a str>,
}

pub(super) fn effective_job_defaults<'a>(
    wf: &RunDefaults<'a>,
    job: &'a Mapping,
) -> RunDefaults<'a> {
    let job_defaults = run_defaults(job);
    RunDefaults {
        shell: job_defaults
            .shell
            .or(wf.shell)
            .or_else(|| windows_default_shell(job)),
        workdir: job_defaults.workdir.or(wf.workdir),
    }
}

pub(super) fn run_defaults(mapping: &Mapping) -> RunDefaults<'_> {
    let run = mapping_get(mapping, "defaults")
        .and_then(Value::as_mapping)
        .and_then(|d| mapping_get(d, "run"))
        .and_then(Value::as_mapping);
    RunDefaults {
        shell: run
            .and_then(|r| mapping_get(r, "shell"))
            .and_then(Value::as_str),
        workdir: run
            .and_then(|r| mapping_get(r, "working-directory"))
            .and_then(Value::as_str),
    }
}

fn is_windows_runner_label(label: &str) -> bool {
    let lower = label.to_ascii_lowercase();
    lower == "windows" || lower.starts_with("windows-")
}

fn windows_default_shell(job: &Mapping) -> Option<&'static str> {
    let is_windows = match mapping_get(job, "runs-on")? {
        Value::String(label) => is_windows_runner_label(label),
        Value::Sequence(items) => items
            .iter()
            .any(|i| i.as_str().is_some_and(is_windows_runner_label)),
        _ => false,
    };
    is_windows.then_some("pwsh")
}

pub(super) fn mapping_get<'a>(map: &'a Mapping, name: &str) -> Option<&'a Value> {
    map.get(Value::String(name.to_owned()))
}

pub(super) fn is_posix_shell(shell: Option<&str>) -> bool {
    let Some(shell) = shell else {
        return true;
    };
    let head = shell
        .split_whitespace()
        .next()
        .unwrap_or("")
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("");
    matches!(head, "bash" | "sh" | "zsh" | "dash" | "ash" | "ksh")
}
