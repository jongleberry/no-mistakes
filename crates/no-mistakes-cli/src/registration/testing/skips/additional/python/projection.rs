use super::{Cases, Index};
use dashmap::DashMap;
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(in super::super::super) struct Projection(DashMap<PathBuf, Result<Cases, String>>);

impl Index {
    pub(in super::super::super) fn project(self, collect_bodies: bool) -> Projection {
        // Attribute inherited tests to their declarations, including for suppression.
        let groups: Vec<_> = self
            .modules
            .par_iter()
            .map(|(path, (source, module))| {
                super::collect(module, source, &self, path, collect_bodies).0
            })
            .collect();
        let mut files = BTreeMap::<PathBuf, Cases>::new();
        for (path, cases) in groups.into_iter().flatten() {
            files.entry(path).or_default().extend(cases);
        }
        Projection(
            files
                .into_iter()
                .map(|(path, mut cases)| {
                    cases.deduplicate();
                    (path, Ok(cases))
                })
                .chain(
                    self.errors
                        .into_iter()
                        .map(|(path, error)| (path, Err(error))),
                )
                .collect(),
        )
    }
}

impl Projection {
    // Each selected file is consumed once by the rule's per-file pass.
    pub(in super::super::super) fn take(&self, path: &Path) -> Result<Cases, String> {
        self.0
            .remove(path)
            .map(|(_, cases)| cases)
            .unwrap_or_else(|| Ok(Cases::default()))
    }
}

impl Cases {
    fn deduplicate(&mut self) {
        // Multiple selected subclasses can run the very same source declaration.
        let mut bodies = BTreeMap::new();
        for mut body in std::mem::take(&mut self.bodies) {
            let classes = std::mem::take(&mut body.collecting_classes);
            bodies
                .entry(body.line)
                .or_insert(body)
                .collecting_classes
                .extend(classes);
        }
        self.bodies = bodies.into_values().collect();
        let mut skips = std::collections::BTreeSet::new();
        self.skips
            .retain(|(line, _, message)| skips.insert((*line, message.clone())));
    }

    pub(super) fn extend(&mut self, other: Self) {
        self.bodies.extend(other.bodies);
        self.body_gaps.extend(other.body_gaps);
        self.skip_gaps.extend(other.skip_gaps);
        self.gaps.extend(other.gaps);
        self.skips.extend(other.skips);
    }
}
