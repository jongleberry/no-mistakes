use super::ScopeScan;
use super::{mapping_key, shell};
use serde_yaml::{Mapping, Value};

pub(super) fn scan_default_shell(
    script: &str,
    job: Option<&Mapping>,
    scan: &mut ScopeScan,
) -> bool {
    match runner_os(job) {
        RunnerOs::Windows => {
            shell::scan_powershell_script(script, scan);
            shell::scan_invocations(script, scan);
            true
        }
        RunnerOs::Posix => {
            shell::scan_posix_script(script, scan);
            false
        }
        RunnerOs::Unknown => {
            shell::scan_posix_script(script, scan);
            shell::scan_powershell_script_lenient(script, scan);
            false
        }
    }
}

enum RunnerOs {
    Windows,
    Posix,
    Unknown,
}

fn runner_os(job: Option<&Mapping>) -> RunnerOs {
    let Some(job) = job else {
        return RunnerOs::Unknown;
    };
    let Some(runs_on) = mapping_key(job, "runs-on") else {
        return RunnerOs::Unknown;
    };
    let mut labels = Vec::new();
    match runs_on {
        Value::String(label) => labels.push(label.as_str()),
        Value::Sequence(items) => {
            labels.extend(items.iter().filter_map(Value::as_str));
        }
        _ => return RunnerOs::Unknown,
    }
    if labels.is_empty() {
        return RunnerOs::Unknown;
    }
    let mut posix = false;
    for label in &labels {
        let lower = label.to_ascii_lowercase();
        if lower.contains("${{") {
            return RunnerOs::Unknown;
        }
        if lower.starts_with("windows") {
            return RunnerOs::Windows;
        }
        if lower.starts_with("ubuntu")
            || lower.starts_with("macos")
            || lower == "linux"
            || lower == "mac"
        {
            posix = true;
        }
    }
    if posix {
        RunnerOs::Posix
    } else {
        RunnerOs::Unknown
    }
}
