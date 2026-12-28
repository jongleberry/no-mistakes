//! Builds whose certain output is available only after their pipeline finishes.

use super::super::built::{BuildCertainty, BuiltImages};
use super::super::docker;
use super::local_images::{built_keys, insert_built};
use crate::shell_commands::Command;
use rustc_hash::FxHashMap;
use std::collections::BTreeMap;

#[derive(Default)]
struct PipelineState {
    builds: Vec<(String, BuildCertainty)>,
    removals: Vec<String>,
    pruned_prefixes: Vec<String>,
    unreadable_removal: bool,
}

#[derive(Default)]
pub(super) struct PipelineBuilds {
    pending: BTreeMap<usize, PipelineState>,
}

impl PipelineBuilds {
    pub(super) fn defer(&mut self, end: usize, keys: Vec<String>, certainty: BuildCertainty) {
        let state = self.pending.entry(end).or_default();
        if state.unreadable_removal {
            return;
        }
        state.builds.extend(
            keys.into_iter()
                .filter(|key| !state.removals.contains(key))
                .filter(|key| {
                    !state
                        .pruned_prefixes
                        .iter()
                        .any(|prefix| key.starts_with(prefix))
                })
                .map(|key| (key, certainty)),
        );
    }

    pub(super) fn remove(&mut self, end: usize, keys: &[String], unreadable: bool) {
        let state = self.pending.entry(end).or_default();
        if unreadable {
            state.unreadable_removal = true;
            state.builds.clear();
            return;
        }
        state.removals.extend(keys.iter().cloned());
        state.builds.retain(|(key, _)| !keys.contains(key));
    }

    pub(super) fn prune(&mut self, end: usize, target: &super::super::docker::DockerTarget) {
        let state = self.pending.entry(end).or_default();
        let Some(key) = target.key() else {
            state.unreadable_removal = true;
            state.builds.clear();
            return;
        };
        let prefix = format!("{key}\u{0}");
        state.pruned_prefixes.push(prefix.clone());
        state.builds.retain(|(key, _)| !key.starts_with(&prefix));
    }

    pub(super) fn promote_before(&mut self, built: &mut BuiltImages, offset: usize) {
        while let Some((&end, _)) = self.pending.first_key_value() {
            if end > offset {
                break;
            }
            let Some((_, finished)) = self.pending.pop_first() else {
                break;
            };
            if finished.unreadable_removal {
                continue;
            }
            for (key, certainty) in finished.builds {
                if !finished.removals.contains(&key) {
                    built.insert(key, certainty);
                }
            }
        }
    }
}

pub(super) fn record_fact(
    command: &Command,
    fact: &docker::Fact,
    effective: &FxHashMap<String, String>,
    expression_env: &FxHashMap<String, String>,
    built: &mut BuiltImages,
    certainty: BuildCertainty,
    pipeline_builds: &mut PipelineBuilds,
) -> bool {
    let Some(pipeline) = command.pipeline else {
        return false;
    };
    match fact {
        docker::Fact::Built {
            tags,
            target,
            uncertain_output,
        } => {
            insert_built(
                tags,
                target,
                effective,
                expression_env,
                built,
                BuildCertainty::Uncertain,
            );
            if !uncertain_output && certainty != BuildCertainty::Uncertain {
                let keys = built_keys(tags, target, effective, expression_env);
                pipeline_builds.defer(pipeline.end, keys, certainty);
            }
            true
        }
        docker::Fact::Removed {
            references,
            target,
            unreadable,
        } => {
            let keys = built_keys(references, target, effective, expression_env);
            pipeline_builds.remove(
                pipeline.end,
                &keys,
                *unreadable || keys.len() != references.len(),
            );
            false
        }
        docker::Fact::Pruned { target } => {
            pipeline_builds.prune(pipeline.end, target);
            false
        }
        _ => false,
    }
}
