//! The Dart files that a change can reach through a directive that leads nowhere.
use super::{DepGraph, NodeId};
use std::path::{Path, PathBuf};

/// A directive that could lead from some of the files to a change.
pub struct DartGapReach {
    pub file: PathBuf,
    pub line: u32,
    pub detail: String,
    pub changed: PathBuf,
    /// The files that are, or that depend on, `file`.
    pub dependents: Vec<PathBuf>,
}

impl DepGraph {
    /// The gaps that a change to `changed` can pass through, each with the
    /// `candidates` behind it.
    pub fn dart_gaps_reaching(
        &self,
        changed: &[&Path],
        candidates: &[PathBuf],
    ) -> Vec<DartGapReach> {
        let gaps = self.dart.gaps().iter();
        gaps.filter_map(|gap| {
            let changed = gap.leads_to(changed)?.to_path_buf();
            let behind = self.dependents_of(&[NodeId::file(gap.file.clone())], None, None);
            let mut behind: crate::fx::PathSet = behind
                .into_iter()
                .filter_map(|entry| entry.node.as_file().map(Path::to_path_buf))
                .collect();
            behind.insert(gap.file.clone());
            let dependents = candidates.iter().filter(|path| behind.contains(*path));
            Some(DartGapReach {
                file: gap.file.clone(),
                line: gap.line,
                detail: gap.detail.clone(),
                changed,
                dependents: dependents.cloned().collect(),
            })
        })
        .filter(|gap| !gap.dependents.is_empty())
        .collect()
    }
}
