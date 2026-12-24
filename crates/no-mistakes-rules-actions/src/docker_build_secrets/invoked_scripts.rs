use super::env_bindings::EnvBindings;
use super::findings::unresolved;
use super::options::CompiledOptions;
use super::shell_build::{check_script_with_dir, ShellScanCtx};
use super::shell_invoke::{DirState, InvokedScript};
use super::shell_walk::constants::ScriptOrigin;
use super::ActionScriptRef;
use crate::workflow_script_paths::scripts::resolve_rel_path;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};

use std::collections::{BTreeMap, BTreeSet, VecDeque};

const MAX_INVOKED_SCRIPT_VISITS: usize = 64;

/// A script is scanned again for each `env:` it is reached with.
#[derive(Default)]
pub(super) struct ScriptScanState {
    visited: BTreeSet<(String, String, bool, bool, EnvBindings)>,
    scanned: BTreeMap<(String, bool, bool, EnvBindings), Vec<InvokedScript>>,
    reported_paths: BTreeSet<String>,
}

struct Call {
    base: String,
    path: String,
    sourced: bool,
    unknown_dir: bool,
    /// The scripts that led here, outermost first.
    chain: Vec<String>,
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
    enqueue_invoked(&base, &[], tokens, &mut queue);
    let mut visits = 0usize;
    while let Some(call) = queue.pop_front() {
        let Call {
            base: call_base,
            path,
            sourced,
            unknown_dir,
            mut chain,
        } = call;
        let visit_key = (
            call_base.clone(),
            path.clone(),
            sourced,
            unknown_dir,
            scan.env.clone(),
        );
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
        let cache_key = (path.clone(), sourced, unknown_dir, scan.env.clone());
        chain.push(path.clone());
        let nested = if let Some(cached) = state.scanned.get(&cache_key) {
            cached.clone()
        } else {
            let mut local = AnalysisDiagnostics::default();
            let discovered = match (scan.load_script)(&path) {
                ActionScriptRef::Found(src) => {
                    let ctx = ShellScanCtx {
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
                    };
                    let dir = if unknown_dir {
                        DirState::Unknown
                    } else {
                        DirState::root()
                    };
                    let mut invoked = Vec::new();
                    check_script_with_dir(&ctx, &src, dir, 0, &mut local, &mut invoked);
                    invoked
                }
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
        enqueue_invoked(&call_base, &chain, &nested, &mut queue);
    }
}

fn enqueue_invoked(
    caller_base: &str,
    chain: &[String],
    items: &[InvokedScript],
    queue: &mut VecDeque<Call>,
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
        let Some(path) = path else { continue };
        // A script that names itself through a variable after a `cd` gets a
        // new folder every round. One re-entry reads it from the new folder.
        if item.target.is_some() && chain.iter().filter(|entry| **entry == path).count() >= 2 {
            continue;
        }
        queue.push_back(Call {
            base: call_base,
            path,
            sourced: item.sourced,
            unknown_dir: item.unknown_dir,
            chain: chain.to_vec(),
        });
    }
}

fn merge_unique<T: PartialEq>(target: &mut Vec<T>, items: Vec<T>) {
    items.into_iter().for_each(|i| {
        if !target.contains(&i) {
            target.push(i);
        }
    });
}
