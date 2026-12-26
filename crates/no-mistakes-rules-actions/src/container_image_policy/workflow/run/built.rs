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
    possible: bool,
}

#[derive(Clone, Default)]
pub(super) struct BuiltImages {
    entries: FxHashMap<String, Builds>,
}

impl BuiltImages {
    pub(super) fn insert(&mut self, key: String, certainty: BuildCertainty) {
        let builds = self.entries.entry(key).or_default();
        builds.possible = true;
        match certainty {
            BuildCertainty::Certain => builds.certain = true,
            BuildCertainty::SameStep(step) => {
                builds.same_steps.insert(step);
            }
            BuildCertainty::Uncertain => {}
        }
    }

    pub(super) fn merge(&mut self, other: &Self) {
        for (key, builds) in &other.entries {
            let merged = self.entries.entry(key.clone()).or_default();
            merged.certain |= builds.certain;
            merged.same_steps.extend(builds.same_steps.iter().copied());
            merged.possible |= builds.possible;
        }
    }

    pub(super) fn presence(&self, key: &str, current_step: usize) -> Option<BuildCertainty> {
        let builds = self.entries.get(key)?;
        if builds.certain || builds.same_steps.contains(&current_step) {
            return Some(BuildCertainty::Certain);
        }
        builds.possible.then_some(BuildCertainty::Uncertain)
    }
}
