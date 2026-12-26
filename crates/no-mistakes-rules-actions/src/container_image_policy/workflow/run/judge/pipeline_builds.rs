//! Builds whose certain output is available only after their pipeline finishes.

use super::super::built::{BuildCertainty, BuiltImages};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct PipelineBuilds {
    pending: BTreeMap<usize, Vec<(String, BuildCertainty)>>,
}

impl PipelineBuilds {
    pub(super) fn defer(&mut self, end: usize, keys: Vec<String>, certainty: BuildCertainty) {
        self.pending
            .entry(end)
            .or_default()
            .extend(keys.into_iter().map(|key| (key, certainty)));
    }

    pub(super) fn remove(&mut self, end: usize, keys: &[String], unreadable: bool) {
        let Some(pending) = self.pending.get_mut(&end) else {
            return;
        };
        if unreadable {
            pending.clear();
            return;
        }
        pending.retain(|(key, _)| !keys.contains(key));
    }

    pub(super) fn promote_before(&mut self, built: &mut BuiltImages, offset: usize) {
        while let Some((&end, _)) = self.pending.first_key_value() {
            if end > offset {
                break;
            }
            let Some((_, finished)) = self.pending.pop_first() else {
                break;
            };
            for (key, certainty) in finished {
                built.insert(key, certainty);
            }
        }
    }
}
