//! What unread code could add to an answer about name references. Every query
//! that lists or counts references reports it.
use super::view::View;
use crate::codebase::dependencies::graph::{FilesByName, ReferenceFacts};
use crate::codebase::queries::diagnostics::QueryDiagnostics;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Each place in the code that could add a reference, with its message.
pub(super) struct UnreadUses<'a> {
    view: &'a View,
    facts: ReferenceFacts<'a>,
    by_name: FilesByName<'a>,
    found: BTreeSet<(PathBuf, Option<usize>, String)>,
}

impl<'a> UnreadUses<'a> {
    pub(super) fn new(view: &'a View) -> Self {
        let facts = view.as_ref_facts();
        Self {
            view,
            by_name: facts.files_by_name(),
            facts,
            found: BTreeSet::new(),
        }
    }

    /// Adds what could use `name` of `file` besides the `known` files. Returns
    /// whether there is any.
    pub(super) fn add(&mut self, file: &Path, name: &str, known: &BTreeSet<PathBuf>) -> bool {
        let possible = self.facts.possible_uses(file, name, known, &self.by_name);
        let entries = possible.iter();
        let entries = entries.map(|one| (one.file.clone(), one.line, one.message()));
        self.found.extend(entries);
        !possible.is_empty()
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = (&Path, &str)> {
        let found = self.found.iter();
        found.map(|(file, _, message)| (file.as_path(), message.as_str()))
    }

    /// Together with the files that could not be read at all.
    pub(super) fn diagnostics(&self) -> QueryDiagnostics {
        let view = self.view;
        let mut gaps = QueryDiagnostics::operational_gaps(&view.root, &view.unread_files());
        for (file, message) in self.iter() {
            gaps.record_unread_include(file, &view.root, message.to_string());
        }
        gaps
    }
}
