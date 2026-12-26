//! Builds whose certain output is available only after their pipeline finishes.

use super::super::built::{BuildCertainty, BuiltImages};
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
