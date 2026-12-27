//! Local image tags indexed by whether their build definitely runs.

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
        let builds = self.entries.get(key)?;
        if builds.same_steps.contains(&current_step) || (builds.certain && success_correlated) {
            return Some(BuildCertainty::Certain);
        }
        if builds.removed_same_steps.contains(&current_step) {
            return None;
        }
        builds.possible.then_some(BuildCertainty::Uncertain)
    }
}
