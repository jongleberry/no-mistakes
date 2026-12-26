//! Local image presence updates from build and removal facts.

use super::super::built::{BuildCertainty, BuiltImages};
use super::super::docker;
use rustc_hash::FxHashMap;

pub(super) fn remove_built(
    references: &[docker::Reference],
    target: &docker::DockerTarget,
    env: &FxHashMap<String, String>,
    expression_env: &FxHashMap<String, String>,
    built: &mut BuiltImages,
    certainty: BuildCertainty,
    mut unreadable: bool,
) {
    if target.key().is_none() && !references.is_empty() {
        built.invalidate_all();
        return;
    }
    for reference in references {
        let Ok(resolved) =
            super::super::identity::shell_identity(&reference.text, env, expression_env)
        else {
            unreadable = true;
            continue;
        };
        if let Some(key) = docker::built_image_key(target, &resolved) {
            built.remove(&key, certainty);
        }
    }
    if unreadable {
        built.invalidate_all();
    }
}

pub(super) fn built_keys(
    tags: &[docker::Reference],
    target: &docker::DockerTarget,
    env: &FxHashMap<String, String>,
    expression_env: &FxHashMap<String, String>,
) -> Vec<String> {
    tags.iter()
        .filter_map(|tag| {
            super::super::identity::shell_identity(&tag.text, env, expression_env).ok()
        })
        .filter_map(|resolved| docker::built_image_key(target, &resolved))
        .collect()
}

pub(super) fn insert_built(
    tags: &[docker::Reference],
    target: &docker::DockerTarget,
    env: &FxHashMap<String, String>,
    expression_env: &FxHashMap<String, String>,
    built: &mut BuiltImages,
    certainty: BuildCertainty,
) {
    for key in built_keys(tags, target, env, expression_env) {
        built.insert(key, certainty);
    }
}
