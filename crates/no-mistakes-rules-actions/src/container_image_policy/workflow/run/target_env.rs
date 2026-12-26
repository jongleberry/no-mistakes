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

fn docker_target_name(name: &str) -> bool {
    matches!(name, "DOCKER_CONFIG" | "DOCKER_CONTEXT" | "DOCKER_HOST")
}

fn unknown_key(name: &str) -> String {
    format!("\0docker-target-unknown:{name}")
}

pub(super) fn docker_target_unknown(env: &FxHashMap<String, String>, name: &str) -> bool {
    env.contains_key(&unknown_key(name))
}

pub(super) fn invalidate_docker_targets(env: &mut FxHashMap<String, String>) {
    for name in ["DOCKER_CONFIG", "DOCKER_CONTEXT", "DOCKER_HOST"] {
        invalidate(env, name);
    }
}
