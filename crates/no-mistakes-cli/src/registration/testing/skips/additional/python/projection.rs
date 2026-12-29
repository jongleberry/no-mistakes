use super::{Cases, Index};
use dashmap::DashMap;
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(in super::super::super) struct Projection(DashMap<PathBuf, Result<Cases, String>>);

impl Index {
    pub(in super::super::super) fn project(self) -> Projection {
        // Attribute inherited tests to their declarations, including for suppression.
        let groups: Vec<_> = self
            .modules
            .par_iter()
            .map(|(path, (source, module))| super::collect(module, source, &self, path))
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
    pub(super) fn extend(&mut self, other: Self) {
        self.bodies.extend(other.bodies);
        self.body_gaps.extend(other.body_gaps);
        self.skip_gaps.extend(other.skip_gaps);
        self.gaps.extend(other.gaps);
        self.skips.extend(other.skips);
    }
}
