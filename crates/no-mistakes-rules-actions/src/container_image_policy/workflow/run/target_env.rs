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

pub(super) const AUTO_EXPORT: &str = "\0allexport";

/// Inherited values are exported by default. A bare export can also set
/// the attribute before the name has a value.
pub(super) fn is_exported(env: &FxHashMap<String, String>, name: &str) -> bool {
    !env.contains_key(&shell_local_key(name))
        && (env.contains_key(name)
            || env.contains_key(&export_key(name))
            || docker_target_unknown(env, name).is_some_and(|revision| !revision.is_empty()))
}

fn export_key(name: &str) -> String {
    format!("\0export:{name}")
}

pub(super) fn copy_binding(
    from: &FxHashMap<String, String>,
    to: &mut FxHashMap<String, String>,
    name: &str,
) {
    for key in [
        name.to_owned(),
        shell_local_key(name),
        export_key(name),
        unknown_key(name),
    ] {
        if let Some(value) = from.get(&key) {
            to.insert(key, value.clone());
        } else {
            to.remove(&key);
        }
    }
}

/// Mark a binding visible only to shell expansion.
pub(super) fn mark_shell_local(env: &mut FxHashMap<String, String>, name: &str) {
    env.remove(&export_key(name));
    env.insert(shell_local_key(name), String::new());
}

/// Mark a shell binding written through `export` as visible to child processes.
pub(super) fn mark_process(env: &mut FxHashMap<String, String>, name: &str) {
    env.insert(export_key(name), String::new());
    env.remove(&shell_local_key(name));
}

/// Copy only the bindings a child process can inherit.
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
            continue;
        }
        out.insert(name.clone(), value.clone());
    }
    out
}

fn shell_local_key(name: &str) -> String {
    format!("\0shell-local:{name}")
}
