//! Local image presence updates from build and removal facts.

use super::super::built::{BuildCertainty, BuiltImages};
use super::super::{docker, env};
use rustc_hash::FxHashMap;

pub(super) fn remove_built(
    references: &[docker::Reference],
    target: &docker::DockerTarget,
    env: &FxHashMap<String, String>,
    built: &mut BuiltImages,
    certainty: BuildCertainty,
) {
    let mut unreadable = false;
    for reference in references {
        let Ok(resolved) = env::resolve_shell(&reference.text, env) else {
            unreadable = true;
            continue;
        };
        if resolved.contains("${{") {
            unreadable = true;
            continue;
        }
        if let Some(key) = docker::built_image_key(target, &resolved) {
            built.remove(&key, certainty);
        }
    }
    if unreadable {
        built.invalidate_all();
    }
}

pub(super) fn insert_built(
    tags: &[docker::Reference],
    target: &docker::DockerTarget,
    env: &FxHashMap<String, String>,
    built: &mut BuiltImages,
    certainty: BuildCertainty,
) {
    for tag in tags {
        if let Ok(resolved) = env::resolve_shell(&tag.text, env) {
            if !resolved.contains("${{") {
                if let Some(key) = docker::built_image_key(target, &resolved) {
                    built.insert(key, certainty);
                }
            }
        }
    }
}
