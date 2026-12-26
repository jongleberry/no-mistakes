//! Shell resolution, YAML defaults, and reporting helpers for `gh_api_shell::workflow`.

use super::workflow::WorkflowScan;
use super::{find_gh_api_line, unanalyzable_finding};
use serde_yaml::{Mapping, Value};

pub(super) struct RunDefaults<'a> {
    pub(super) shell: Option<&'a str>,
}

pub(super) enum EffectiveShell<'a> {
    Posix,
    NonPosix(&'a str),
    Unknown(String),
    UnrecognizedRunner,
}

pub(super) fn resolve_shell<'a>(
    shell: Option<&'a str>,
    job: Option<&Mapping>,
    composite: bool,
) -> EffectiveShell<'a> {
    if let Some(shell) = shell {
        return classify_shell_template(shell);
    }
    if composite {
        return EffectiveShell::Unknown("unspecified".to_owned());
    }
    let Some(job) = job else {
        return EffectiveShell::Posix;
    };
    if mapping_get(job, "container").is_some() {
        return EffectiveShell::Posix;
    }
    let Some(runs_on) = mapping_get(job, "runs-on") else {
        return EffectiveShell::UnrecognizedRunner;
    };
    if is_windows_runner(runs_on) {
        EffectiveShell::NonPosix("pwsh")
    } else if is_posix_runner(runs_on) {
        EffectiveShell::Posix
    } else {
        EffectiveShell::UnrecognizedRunner
    }
}

fn classify_shell_template(shell: &str) -> EffectiveShell<'_> {
    let head = shell
        .split_whitespace()
        .next()
        .unwrap_or(shell)
        .trim_matches('"');
    let base = head.rsplit(['/', '\\']).next().unwrap_or(head);
    let lower = base.to_ascii_lowercase();
    let clean = lower.strip_suffix(".exe").unwrap_or(&lower);
    match clean {
        "bash" | "sh" | "zsh" | "dash" | "ash" | "ksh" => EffectiveShell::Posix,
        "pwsh" | "powershell" | "cmd" | "python" | "python3" => EffectiveShell::NonPosix(base),
        _ => EffectiveShell::Unknown(shell.to_owned()),
    }
}

fn is_windows_runner(val: &Value) -> bool {
    match val {
        Value::String(s) => {
            let l = s.to_ascii_lowercase();
            l == "windows" || l.starts_with("windows-")
        }
        Value::Sequence(items) => items.iter().any(is_windows_runner),
        Value::Mapping(map) => mapping_get(map, "labels").is_some_and(is_windows_runner),
        _ => false,
    }
}

fn is_posix_runner(val: &Value) -> bool {
    match val {
        Value::String(s) => {
            let l = s.to_ascii_lowercase();
            !l.contains("${{")
                && (matches!(l.as_str(), "linux" | "macos")
                    || l.starts_with("ubuntu-")
                    || l.starts_with("macos-"))
        }
        Value::Sequence(items) => {
            !items
                .iter()
                .any(|i| i.as_str().is_some_and(|s| s.contains("${{")))
                && items.iter().any(is_posix_runner)
        }
        Value::Mapping(map) => mapping_get(map, "labels").is_some_and(is_posix_runner),
        _ => false,
    }
}

pub(super) fn report_unparsed_shell(
    scan: &mut WorkflowScan<'_>,
    script: &str,
    base_line: usize,
    shell: &str,
) {
    if let Some(rel_line) = find_gh_api_line(script) {
        let line = base_line + rel_line.saturating_sub(1);
        let detail = format!(
            "runs `gh api` under shell `{shell}`, which this rule cannot parse for unquoted path characters"
        );
        scan.diagnostics.unanalyzable(
            scan.policy,
            unanalyzable_finding(scan.rel, line, &detail, scan.messages.rule_message),
        );
    }
}

pub(super) fn report_unrecognized_runner(
    scan: &mut WorkflowScan<'_>,
    script: &str,
    base_line: usize,
) {
    if let Some(rel_line) = find_gh_api_line(script) {
        let line = base_line + rel_line.saturating_sub(1);
        let detail = "cannot tell the default shell from `runs-on`; set `shell:` on the step or in `defaults.run`";
        scan.diagnostics.unanalyzable(
            scan.policy,
            unanalyzable_finding(scan.rel, line, detail, scan.messages.rule_message),
        );
    }
}

pub(super) fn run_defaults(map: &Mapping) -> RunDefaults<'_> {
    let shell = mapping_get(map, "defaults")
        .and_then(Value::as_mapping)
        .and_then(|d| mapping_get(d, "run"))
        .and_then(Value::as_mapping)
        .and_then(|r| mapping_get(r, "shell"))
        .and_then(Value::as_str);
    RunDefaults { shell }
}

pub(super) fn scalar_name(key: &Value) -> String {
    match key {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => "job".to_owned(),
    }
}

pub(super) fn mapping_get<'a>(map: &'a Mapping, key: &str) -> Option<&'a Value> {
    map.get(Value::String(key.to_owned()))
}
