//! Docker daemon selection metadata inside a shell environment map.

use rustc_hash::FxHashMap;

pub(super) fn insert_value(env: &mut FxHashMap<String, String>, name: &str, value: &str) {
    env.insert(name.to_owned(), value.to_owned());
    if docker_target_name(name) {
        env.remove(&unknown_key(name));
    }
}

pub(super) fn invalidate(env: &mut FxHashMap<String, String>, name: &str) {
    env.remove(name);
    if docker_target_name(name) {
        env.insert(unknown_key(name), String::new());
    }
}

/// Invalidate a name written through `GITHUB_ENV`. A nonempty revision is a
/// symbolic value: two steps after the same write batch still select one
/// daemon, whatever value the write produced.
pub(super) fn invalidate_exported(env: &mut FxHashMap<String, String>, name: &str, revision: u64) {
    env.remove(name);
    if docker_target_name(name) {
        env.insert(unknown_key(name), revision.to_string());
    }
}

pub(super) fn docker_target_name(name: &str) -> bool {
    matches!(name, "DOCKER_CONFIG" | "DOCKER_CONTEXT" | "DOCKER_HOST")
}

fn unknown_key(name: &str) -> String {
    format!("\0docker-target-unknown:{name}")
}

pub(super) fn docker_target_unknown<'a>(
    env: &'a FxHashMap<String, String>,
    name: &str,
) -> Option<&'a str> {
    env.get(&unknown_key(name)).map(String::as_str)
}

pub(super) fn invalidate_exported_docker_targets(
    env: &mut FxHashMap<String, String>,
    revision: u64,
) {
    for name in ["DOCKER_CONFIG", "DOCKER_CONTEXT", "DOCKER_HOST"] {
        invalidate_exported(env, name, revision);
    }
}

/// Mark a shell binding that is not known to be exported to child processes.
pub(super) fn mark_shell_local(env: &mut FxHashMap<String, String>, name: &str) {
    env.insert(shell_local_key(name), String::new());
}

/// Mark a shell binding written through `export` as visible to child processes.
pub(super) fn mark_process(env: &mut FxHashMap<String, String>, name: &str) {
    env.remove(&shell_local_key(name));
}

/// Copy only the bindings a child process can inherit. Shell-local Docker
/// selectors are unknown rather than guessed to be present or absent.
pub(super) fn process_environment(env: &FxHashMap<String, String>) -> FxHashMap<String, String> {
    let mut out = FxHashMap::default();
    for (name, value) in env {
        if name.starts_with("\0docker-target-unknown:") {
            out.insert(name.clone(), value.clone());
            continue;
        }
        if name.starts_with('\0') {
            continue;
        }
        if env.contains_key(&shell_local_key(name)) {
            if docker_target_name(name) {
                out.insert(unknown_key(name), String::new());
            }
            continue;
        }
        out.insert(name.clone(), value.clone());
    }
    out
}

fn shell_local_key(name: &str) -> String {
    format!("\0shell-local:{name}")
}
