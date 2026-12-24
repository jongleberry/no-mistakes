//! What a language query could not judge.
use super::load::rel;
use super::view::{Facts, View};
use crate::codebase::queries::diagnostics::QueryDiagnostics;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

const UNREAD: &str = "Configured language file could not be read";

impl View {
    /// The files that could not be read, and the Dart files that could use one
    /// of `names` through a directive that leads nowhere.
    pub(super) fn gaps(&self, names: &BTreeSet<&str>) -> QueryDiagnostics {
        let unread = self.unread_files();
        let mut files: BTreeMap<PathBuf, (&'static str, String)> = unread
            .into_iter()
            .map(|file| (file, ("operational-error", UNREAD.to_string())))
            .collect();
        for (path, message) in self.dart_gaps(names) {
            files.entry(path).or_insert(("missing-facts", message));
        }
        let entries = files
            .into_iter()
            .map(|(file, (reason, message))| (rel(&file, &self.root), reason, message));
        QueryDiagnostics::from_entries(entries.collect())
    }

    fn dart_gaps(&self, names: &BTreeSet<&str>) -> BTreeMap<PathBuf, String> {
        let mut found = BTreeMap::new();
        let Facts::Lang(facts, project, _) = &self.facts else {
            return found;
        };
        let facts = project(facts);
        let libraries = &facts.dart_libraries;
        let Some(declared) = libraries.library_of(&self.abs_file) else {
            return found;
        };
        // Most files read completely, and then there is nothing to search for.
        if libraries.gaps().is_empty() {
            return found;
        }
        // A missing part can use every name that its library sees.
        for gap in libraries
            .gaps()
            .iter()
            .filter(|gap| !gap.hides_dependency())
        {
            if libraries.visible_from(&gap.file).contains(&declared) {
                found
                    .entry(gap.file.clone())
                    .or_insert_with(|| gap.message());
            }
        }
        for (path, file) in &facts.files {
            let used = file
                .references
                .iter()
                .any(|name| names.contains(name.as_str()));
            if !used || libraries.visible_from(path).contains(&declared) {
                continue;
            }
            if let Some(gap) = libraries.gaps_seen_from(path).first() {
                let message = match gap.file == *path {
                    true => gap.message(),
                    false => format!("{}: {}", rel(&gap.file, &self.root), gap.message()),
                };
                found.entry(path.clone()).or_insert(message);
            }
        }
        found
    }
}
