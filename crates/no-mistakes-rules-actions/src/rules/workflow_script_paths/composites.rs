use super::super::host::ActionsRuleHost;
use crate::workflow_script_paths::{
    scripts::{self, ScriptHit, ScriptHitKind, WorkingDir},
    working_dir::parse_working_dir,
};
use no_mistakes_invocation::RepoPath;
use serde_yaml::{Mapping, Value};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

const MAX_ACTION_DEPTH: usize = 4;

pub(super) struct CompositeOutcome {
    pub(super) action_path: String,
    pub(super) hits: Vec<ScriptHit>,
}

struct WalkState {
    visited: BTreeMap<String, usize>,
    reported: HashSet<String>,
    hits: Vec<ScriptHit>,
}

pub(super) fn scan_local_action(
    host: &impl ActionsRuleHost,
    uses: &str,
    script_dirs: &[String],
) -> Option<CompositeOutcome> {
    let rel_dir = normalize_local_uses(uses)?;
    let mut state = WalkState {
        visited: BTreeMap::new(),
        reported: HashSet::new(),
        hits: Vec::new(),
    };
    let action_path = walk_action(host, &rel_dir, script_dirs, 0, &mut state);
    for (path, depth) in state.visited {
        if depth >= MAX_ACTION_DEPTH {
            state.hits.push(unanalyzable_hit(
                &path,
                &format!("calls local action `{path}` nested more than {MAX_ACTION_DEPTH} levels deep, so its repository scripts could not be checked against workflow path filters."),
            ));
        }
    }
    Some(CompositeOutcome {
        action_path,
        hits: state.hits,
    })
}

fn walk_action(
    host: &impl ActionsRuleHost,
    rel_dir: &str,
    script_dirs: &[String],
    depth: usize,
    state: &mut WalkState,
) -> String {
    let Some((action_path, full_path, source)) = read_action(host, rel_dir) else {
        let missing = if rel_dir.is_empty() {
            "action.yml".to_string()
        } else {
            format!("{rel_dir}/action.yml")
        };
        if state.reported.insert(format!("missing:{missing}")) {
            state.hits.push(unanalyzable_hit(
                &missing,
                &format!(
                    "calls local action `{missing}`, which could not be read to check repository scripts against workflow path filters."
                ),
            ));
        }
        return missing;
    };
    if state
        .visited
        .get(&action_path)
        .is_some_and(|shallowest| *shallowest <= depth)
    {
        return action_path;
    }
    let scanned = state
        .visited
        .insert(action_path.clone(), depth)
        .is_some_and(|previous| previous < MAX_ACTION_DEPTH);
    if depth >= MAX_ACTION_DEPTH {
        return action_path;
    }
    let Ok(value) = host.parse_loaded_yaml(&full_path, &source, true) else {
        if !scanned && state.reported.insert(format!("yaml:{action_path}")) {
            state.hits.push(unanalyzable_hit(
                &action_path,
                &format!(
                    "calls local action `{action_path}` containing invalid YAML, so its repository scripts could not be checked against workflow path filters."
                ),
            ));
        }
        return action_path;
    };
    let Some(runs) = value.get("runs").and_then(Value::as_mapping) else {
        return action_path;
    };
    if !mapping_get(runs, "using")
        .and_then(Value::as_str)
        .is_some_and(|using| using.eq_ignore_ascii_case("composite"))
    {
        return action_path;
    }
    let Some(steps) = mapping_get(runs, "steps").and_then(Value::as_sequence) else {
        return action_path;
    };
    for step in steps {
        let Some(step) = step.as_mapping() else {
            continue;
        };
        if let Some(run_val) = mapping_get(step, "run").filter(|_| !scanned) {
            if let Some(script) = run_val.as_str() {
                let dir = step_working_dir(step);
                let shell = mapping_get(step, "shell").and_then(Value::as_str);
                state
                    .hits
                    .extend(scripts::scan_run(script, shell, dir, script_dirs));
            } else {
                state.hits.push(unanalyzable_hit(
                    "run",
                    "has a non-string `run` value; write a literal shell script so workflow path filters can be checked.",
                ));
            }
        }
        if let Some(nested) = mapping_get(step, "uses").and_then(Value::as_str) {
            if let Some(nested_dir) = normalize_local_uses(nested) {
                walk_action(host, &nested_dir, script_dirs, depth + 1, state);
            } else if nested.trim().starts_with("./")
                && state
                    .reported
                    .insert(format!("dynamic:{action_path}:{nested}"))
            {
                state.hits.push(unanalyzable_hit(
                    nested,
                    &format!(
                        "uses dynamic local action `{nested}`, which cannot be statically checked against workflow path filters."
                    ),
                ));
            }
        }
    }
    action_path
}

fn unanalyzable_hit(token: &str, detail: &str) -> ScriptHit {
    ScriptHit {
        line: 1,
        kind: ScriptHitKind::Unanalyzable {
            token: token.to_string(),
            detail: detail.to_string(),
        },
    }
}

fn step_working_dir(step: &Mapping) -> WorkingDir {
    match mapping_get(step, "working-directory") {
        None | Some(Value::Null) => WorkingDir::Known(String::new()),
        Some(value) => parse_working_dir(value),
    }
}

fn read_action(host: &impl ActionsRuleHost, rel_dir: &str) -> Option<(String, PathBuf, String)> {
    let root = host.root();
    for filename in ["action.yml", "action.yaml"] {
        let rel = if rel_dir.is_empty() {
            filename.to_string()
        } else {
            format!("{rel_dir}/{filename}")
        };
        let full = RepoPath::resolve_native_path(root, Path::new(&rel));
        // `walk_action` turns `None` into an unanalyzable hit routed through `options.unanalyzable`.
        // ast-grep-ignore: no-discarded-source-read
        if let Ok(source) = host.read_path(&full) {
            return Some((rel, full, source.to_string()));
        }
    }
    None
}

pub(super) fn normalize_local_uses(uses: &str) -> Option<String> {
    let trimmed = uses.trim();
    let rest = trimmed.strip_prefix("./")?;
    if rest.contains("${{") {
        return None;
    }
    scripts::resolve_rel_path("", rest)
}

fn mapping_get<'a>(map: &'a Mapping, key: &str) -> Option<&'a Value> {
    map.get(Value::String(key.to_owned()))
}
