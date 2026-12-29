use serde::{Serialize, Serializer};
use std::collections::BTreeMap;

#[derive(Debug, Serialize)]
pub(super) struct Reference {
    pub file: String,
    pub line: u32,
    pub uncertain: bool,
}

#[derive(Debug, Default)]
pub(super) struct References(BTreeMap<(String, u32), Reference>);

impl References {
    pub fn insert(&mut self, reference: Reference) {
        // One proven occurrence is enough to confirm the line in either visit order.
        self.0
            .entry((reference.file.clone(), reference.line))
            .and_modify(|r| r.uncertain &= reference.uncertain)
            .or_insert(reference);
    }

    pub fn values(&self) -> impl Iterator<Item = &Reference> {
        self.0.values()
    }
}

impl Serialize for References {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.values())
    }
}
