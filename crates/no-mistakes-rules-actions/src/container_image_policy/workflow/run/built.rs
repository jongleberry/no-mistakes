//! Local image tags indexed by whether their build definitely runs.

use super::docker::ENV_UNKNOWN_KEY_PART;
use rustc_hash::{FxHashMap, FxHashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BuildCertainty {
    Certain,
    SameStep(usize),
    Uncertain,
}

#[derive(Clone, Default)]
struct Builds {
    certain: bool,
    same_steps: FxHashSet<usize>,
    removed_same_steps: FxHashSet<usize>,
    possible: bool,
}

#[derive(Clone, Default)]
pub(super) struct BuiltImages {
    entries: FxHashMap<String, Builds>,
}

impl Builds {
    fn presence(&self, current_step: usize, success_correlated: bool) -> Option<BuildCertainty> {
        if self.same_steps.contains(&current_step) || (self.certain && success_correlated) {
            return Some(BuildCertainty::Certain);
        }
        if self.removed_same_steps.contains(&current_step) {
            return None;
        }
        self.possible.then_some(BuildCertainty::Uncertain)
    }
}

impl BuiltImages {
    pub(super) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub(super) fn insert(&mut self, key: String, certainty: BuildCertainty) {
        let builds = self.entries.entry(key).or_default();
        builds.possible = true;
        match certainty {
            BuildCertainty::Certain => builds.certain = true,
            BuildCertainty::SameStep(step) => {
                builds.same_steps.insert(step);
                builds.removed_same_steps.remove(&step);
            }
            BuildCertainty::Uncertain => {}
        }
    }

    pub(super) fn remove(&mut self, key: &str, certainty: BuildCertainty) {
        if certainty == BuildCertainty::Certain {
            self.entries.remove(key);
            return;
        }
        let Some(builds) = self.entries.get_mut(key) else {
            return;
        };
        builds.certain = false;
        builds.same_steps.clear();
        if let BuildCertainty::SameStep(step) = certainty {
            builds.removed_same_steps.insert(step);
        }
    }

    pub(super) fn invalidate_all(&mut self) {
        for builds in self.entries.values_mut() {
            builds.certain = false;
            builds.same_steps.clear();
            builds.removed_same_steps.clear();
        }
    }

    pub(super) fn invalidate_target(&mut self, target_prefix: &str) {
        for (key, builds) in &mut self.entries {
            if key.starts_with(target_prefix) {
                builds.certain = false;
                builds.same_steps.clear();
                builds.removed_same_steps.clear();
            }
        }
    }

    pub(super) fn merge(&mut self, other: &Self) {
        for (key, builds) in &other.entries {
            let merged = self.entries.entry(key.clone()).or_default();
            merged.certain |= builds.certain;
            merged.same_steps.extend(builds.same_steps.iter().copied());
            merged
                .removed_same_steps
                .extend(builds.removed_same_steps.iter().copied());
            merged.possible |= builds.possible;
        }
    }

    pub(super) fn presence(
        &self,
        key: &str,
        current_step: usize,
        success_correlated: bool,
    ) -> Option<BuildCertainty> {
        self.entries
            .get(key)?
            .presence(current_step, success_correlated)
    }

    /// Match an exact target first, then treat a build under an opaquely
    /// unknown daemon as uncertain when this use may select that same daemon.
    pub(super) fn presence_across_unknown_targets(
        &self,
        exact_key: &str,
        image_key: &str,
        current_step: usize,
        success_correlated: bool,
    ) -> Option<BuildCertainty> {
        if let Some(presence) = self.presence(exact_key, current_step, success_correlated) {
            return Some(presence);
        }
        let suffix = format!("\u{0}{image_key}");
        let exact_target = exact_key.strip_suffix(&suffix)?;
        let mut uncertain = false;
        for (key, builds) in &self.entries {
            if key == exact_key || !key.ends_with(&suffix) {
                continue;
            }
            let other_target = &key[..key.len() - suffix.len()];
            let opaque = exact_target.contains(ENV_UNKNOWN_KEY_PART)
                || other_target.contains(ENV_UNKNOWN_KEY_PART);
            if opaque && builds.presence(current_step, success_correlated).is_some() {
                uncertain = true;
            }
        }
        uncertain.then_some(BuildCertainty::Uncertain)
    }
}
