//! What the graph records about Go besides its edges.
use super::{emit_parsed_subject_edges, EdgeKind, PathInterner};
use crate::codebase::lang_frontends::{CorrespondenceFacts, LangFactMap};
use crate::fx::{FxHashMap, PathSet};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(crate) struct GoGraphFacts {
    pub(crate) interface_gaps: Vec<(PathBuf, String)>,
    /// The files of its own folder that each file imports or names.
    subjects: FxHashMap<PathBuf, PathSet>,
}

impl GoGraphFacts {
    /// Whether `file` and `target` share a folder and nothing in `file` names
    /// `target`. Running in the same package does not make it a subject.
    pub(crate) fn only_shares_folder(&self, file: &Path, target: &Path) -> bool {
        file.parent() == target.parent()
            && self
                .subjects
                .get(file)
                .is_some_and(|subjects| !subjects.contains(target))
    }

    pub(super) fn record_subjects(
        &mut self,
        facts: &LangFactMap,
        symbols: &CorrespondenceFacts,
        interner: &PathInterner,
    ) {
        for (path, file) in &facts.files {
            let imports = file.imports.iter();
            let modules = imports.flat_map(|import| facts.go_modules(path, import));
            let imported = modules.filter_map(|module| facts.files_by_module.get(module));
            let beside = imported
                .flatten()
                .filter(|target| target.parent() == path.parent());
            self.subjects
                .insert(path.clone(), beside.cloned().collect());
        }
        let mut named = Vec::new();
        emit_parsed_subject_edges(facts, symbols, EdgeKind::GoReference, &mut named, interner);
        for (source, target, _) in &named {
            if let Some((source, target)) = source.as_file().zip(target.as_file()) {
                let subjects = self.subjects.entry(source.to_owned()).or_default();
                subjects.insert(target.to_owned());
            }
        }
    }
}
