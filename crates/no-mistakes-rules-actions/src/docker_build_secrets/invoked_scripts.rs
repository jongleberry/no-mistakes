use super::env_bindings::EnvBindings;
use super::findings::unresolved;
use super::options::CompiledOptions;
use super::shell_build::{check_script_into, ShellScanCtx};
use super::shell_invoke::InvokedScript;
use super::shell_walk::constants::ScriptOrigin;
use super::ActionScriptRef;
use crate::workflow_script_paths::scripts::resolve_rel_path;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};

use std::collections::{BTreeMap, BTreeSet, VecDeque};

const MAX_INVOKED_SCRIPT_VISITS: usize = 64;

/// A script is scanned again for each `env:` it is reached with.
#[derive(Default)]
pub(super) struct ScriptScanState {
    visited: BTreeSet<(String, String, bool, EnvBindings)>,
    scanned: BTreeMap<(String, bool, EnvBindings), Vec<InvokedScript>>,
    reported_paths: BTreeSet<String>,
}

pub(super) struct ScriptScan<'a> {
    pub(super) policy: Unanalyzable,
    pub(super) options: &'a CompiledOptions,
    pub(super) env: &'a EnvBindings,
    pub(super) load_script: &'a dyn Fn(&str) -> ActionScriptRef,
}

pub(super) fn scan_invoked_tokens(
    tokens: &[InvokedScript],
    workdir: Option<&str>,
    scan: &ScriptScan<'_>,
    state: &mut ScriptScanState,
    diagnostics: &mut AnalysisDiagnostics,
) {
    let policy = scan.policy;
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
    while let Some((call_base, path, sourced)) = queue.pop_front() {
        let visit_key = (call_base.clone(), path.clone(), sourced, scan.env.clone());
        if !state.visited.insert(visit_key) {
            continue;
        }
        if visits >= MAX_INVOKED_SCRIPT_VISITS {
            let diag = unresolved(
                &path,
                1,
                "unanalyzable",
                "invoked script traversal limit reached",
            );
            diagnostics.unanalyzable(policy, diag);
            break;
        }
        visits += 1;
        let cache_key = (path.clone(), sourced, scan.env.clone());
        let nested = if let Some(cached) = state.scanned.get(&cache_key) {
            cached.clone()
        } else {
            let mut local = AnalysisDiagnostics::default();
            let discovered = match (scan.load_script)(&path) {
                ActionScriptRef::Found(src) => check_script_into(
                    &ShellScanCtx {
                        rel: &path,
                        base_line: 1,
                        fixed_target: None,
                        script_origin: Some(ScriptOrigin {
                            path: &path,
                            allow_dollar_zero: !sourced,
                        }),
                        policy,
                        options: scan.options,
                        env: scan.env,
                    },
                    &src,
                    &mut local,
                ),
                ActionScriptRef::Unreadable(error) => {
                    let msg = format!("cannot read script ({error})");
                    local.unanalyzable(policy, unresolved(&path, 1, "unanalyzable", &msg));
                    Vec::new()
                }
                ActionScriptRef::Missing => Vec::new(),
            };
            if state.reported_paths.insert(path) {
                diagnostics.append(local);
            } else {
                merge_unique(&mut diagnostics.findings, local.findings);
                merge_unique(&mut diagnostics.advisories, local.advisories);
            }
            state.scanned.insert(cache_key, discovered.clone());
            discovered
        };
        enqueue_invoked(&call_base, &nested, &mut queue);
    }
}

fn enqueue_invoked(
    caller_base: &str,
    items: &[InvokedScript],
    queue: &mut VecDeque<(String, String, bool)>,
) {
    for item in items {
        let Some(call_base) = (if item.from_root {
            Some(item.dir.clone())
        } else if item.dir.is_empty() {
            Some(caller_base.to_owned())
        } else {
            resolve_rel_path(caller_base, &item.dir)
        }) else {
            continue;
        };
        let path = item
            .target
            .clone()
            .or_else(|| resolve_rel_path(&call_base, &item.token));
        if let Some(path) = path {
            queue.push_back((call_base, path, item.sourced));
        }
    }
}

fn merge_unique<T: PartialEq>(target: &mut Vec<T>, items: Vec<T>) {
    items.into_iter().for_each(|i| {
        if !target.contains(&i) {
            target.push(i);
        }
    });
}
