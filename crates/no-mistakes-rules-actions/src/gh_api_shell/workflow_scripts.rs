//! Shell resolution and BFS scanning of workflow-invoked repository scripts.

use super::shell::{check_script, DirState, InvokedScript, ScanEnv};
use super::workflow::{mapping_get, WorkflowScan};
use super::{unanalyzable_finding, ActionScriptRef};
use crate::workflow_script_paths::scripts::resolve_rel_path;
use serde_yaml::{Mapping, Value};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const MAX_INVOKED_SCRIPT_VISITS: usize = 64;

pub(super) enum EffectiveShell<'a> {
    Posix,
    NonPosix(&'a str),
    Unknown(String),
}

#[derive(Default)]
pub(super) struct ScriptState {
    visited: BTreeSet<(String, String)>,
    scanned: BTreeMap<String, Vec<InvokedScript>>,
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
        return EffectiveShell::Unknown("unspecified".to_owned());
    };
    if is_windows_runner(runs_on) {
        EffectiveShell::NonPosix("pwsh")
    } else if is_posix_runner(runs_on) {
        EffectiveShell::Posix
    } else {
        EffectiveShell::Unknown("dynamic runner".to_owned())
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

pub(super) fn scan_invoked(
    scan: &mut WorkflowScan<'_>,
    tokens: &[InvokedScript],
    workdir: Option<&str>,
) {
    let base = match workdir {
        Some(dir) if dir.contains("${{") => return,
        Some(dir) => match resolve_rel_path(".", dir) {
            Some(p) => p,
            None => return,
        },
        None => String::new(),
    };
    let mut queue = VecDeque::new();
    enqueue(&base, tokens, &mut queue);
    let mut visits = 0usize;
    while let Some((call_base, path)) = queue.pop_front() {
        if !scan
            .script_state
            .visited
            .insert((call_base.clone(), path.clone()))
        {
            continue;
        }
        if visits >= MAX_INVOKED_SCRIPT_VISITS {
            scan.diagnostics.unanalyzable(
                scan.policy,
                unanalyzable_finding(&path, 1, "invoked script traversal limit reached"),
            );
            break;
        }
        visits += 1;
        let nested = if let Some(cached) = scan.script_state.scanned.get(&path) {
            cached.clone()
        } else {
            let mut found = Vec::new();
            match (scan.load_script)(&path) {
                ActionScriptRef::Found(src) => check_script(
                    &ScanEnv {
                        rel: &path,
                        base_line: 1,
                        place: None,
                        policy: scan.policy,
                        messages: scan.messages,
                    },
                    &src,
                    DirState::root(),
                    0,
                    &mut scan.diagnostics,
                    &mut found,
                ),
                ActionScriptRef::Unreadable(err) => scan.diagnostics.unanalyzable(
                    scan.policy,
                    unanalyzable_finding(&path, 1, &format!("cannot read invoked script ({err})")),
                ),
                ActionScriptRef::Missing => {}
            }
            scan.script_state.scanned.insert(path, found.clone());
            found
        };
        enqueue(&call_base, &nested, &mut queue);
    }
}

fn enqueue(caller: &str, items: &[InvokedScript], queue: &mut VecDeque<(String, String)>) {
    for item in items {
        let dir = if item.dir.is_empty() {
            Some(caller.to_owned())
        } else {
            resolve_rel_path(caller, &item.dir)
        };
        if let Some(target) = dir.and_then(|d| resolve_rel_path(&d, &item.token)) {
            queue.push_back((caller.to_owned(), target));
        }
    }
}
