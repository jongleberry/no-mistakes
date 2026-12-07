use super::findings::unresolved;
use super::options::CompiledOptions;
use super::shell_build::check_script_into;
use super::shell_invoke::InvokedScript;
use super::ActionScriptRef;
use crate::workflow_script_paths::scripts::resolve_rel_path;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use serde_yaml::{Mapping, Value};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const MAX_INVOKED_SCRIPT_VISITS: usize = 64;

#[derive(Default)]
pub(super) struct ScriptScanState {
    visited: BTreeSet<(String, String)>,
    scanned: BTreeMap<String, Vec<InvokedScript>>,
}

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
    let runs_on = mapping_get(job, "runs-on")?;
    let is_windows = match runs_on {
        Value::String(label) => is_windows_runner_label(label),
        Value::Sequence(items) => items
            .iter()
            .any(|item| item.as_str().is_some_and(is_windows_runner_label)),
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

pub(super) fn scan_invoked_tokens(
    tokens: &[InvokedScript],
    workdir: Option<&str>,
    policy: Unanalyzable,
    options: &CompiledOptions,
    load_script: &dyn Fn(&str) -> ActionScriptRef,
    state: &mut ScriptScanState,
    diagnostics: &mut AnalysisDiagnostics,
) {
    let base = match workdir {
        Some(dir) if dir.contains("${{") => return,
        Some(dir) => match resolve_rel_path(".", dir) {
            Some(path) => path,
            None => return,
        },
        None => String::new(),
    };
    let mut queue = VecDeque::new();
    enqueue_invoked(&base, tokens, &mut queue);
    let mut visits = 0usize;
    while let Some((call_base, path)) = queue.pop_front() {
        if !state.visited.insert((call_base.clone(), path.clone())) {
            continue;
        }
        if visits >= MAX_INVOKED_SCRIPT_VISITS {
            diagnostics.unanalyzable(
                policy,
                unresolved(
                    &path,
                    1,
                    "unanalyzable",
                    "invoked script traversal limit reached",
                ),
            );
            break;
        }
        visits += 1;
        let nested = if let Some(cached) = state.scanned.get(&path) {
            cached.clone()
        } else {
            let discovered = match load_script(&path) {
                ActionScriptRef::Found(src) => {
                    check_script_into(&path, &src, 1, None, policy, options, diagnostics)
                }
                ActionScriptRef::Unreadable(error) => {
                    diagnostics.unanalyzable(
                        policy,
                        unresolved(
                            &path,
                            1,
                            "unanalyzable",
                            &format!("cannot read script ({error})"),
                        ),
                    );
                    Vec::new()
                }
                ActionScriptRef::Missing => Vec::new(),
            };
            state.scanned.insert(path, discovered.clone());
            discovered
        };
        enqueue_invoked(&call_base, &nested, &mut queue);
    }
}

fn enqueue_invoked(
    caller_base: &str,
    items: &[InvokedScript],
    queue: &mut VecDeque<(String, String)>,
) {
    for item in items {
        let Some(call_base) = (if item.dir.is_empty() {
            Some(caller_base.to_owned())
        } else {
            resolve_rel_path(caller_base, &item.dir)
        }) else {
            continue;
        };
        if let Some(path) = resolve_rel_path(&call_base, &item.token) {
            queue.push_back((call_base, path));
        }
    }
}
