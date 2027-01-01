//! Index of checked modules by trailing path segment for unresolved loads.

use super::found::Found;
use super::unresolved::Resolve;
use super::Link;
use crate::nested_controls::extract::{FileControls, Loaded};
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::ts_source::{relative_slash_path, TS_JS_EXTENSIONS};
use no_mistakes_core::fx::{FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};

/// Characters that only mark an alias, as in `@components`, `~ui` or `#lib`.
const ALIAS_MARKS: &[char] = &['@', '~', '#', '$', '^'];

impl Link<'_> {
    pub(super) fn collect_loaded_escape(
        &self,
        path: &Path,
        loaded: &Loaded,
        found: &mut Found,
        unresolved_names: &mut FxHashSet<String>,
    ) {
        match self.resolve_status(path, &loaded.specifier) {
            Resolve::File(module) => self.module(&module, found, unresolved_names),
            Resolve::Unresolved => {
                for candidate in self.tail_matches(path, &loaded.specifier) {
                    self.module(&candidate, found, unresolved_names);
                }
                if loaded.names.is_empty() {
                    unresolved_names.insert("default".to_owned());
                } else {
                    unresolved_names.extend(loaded.names.iter().cloned());
                }
            }
            Resolve::External => {}
        }
    }

    /// Record candidate modules when an escaped barrel re-exports an unresolved target.
    pub(super) fn escape_unresolved_specifier(
        &self,
        path: &Path,
        specifier: &str,
        found: &mut Found,
        unresolved_names: &mut FxHashSet<String>,
    ) {
        for candidate in self.tail_matches(path, specifier) {
            self.module(&candidate, found, unresolved_names);
        }
    }

    /// Modules other than `from` sharing the most trailing path segments with `specifier`.
    fn tail_matches(&self, from: &Path, specifier: &str) -> Vec<PathBuf> {
        let Some(root) = self.root else {
            return Vec::new();
        };
        let index = self
            .tails
            .get_or_init(|| TailIndex::build(root, self.facts));
        index.matching(from, specifier)
    }
}

struct TailEntry {
    file: PathBuf,
    /// Segments before the matched name, from the end.
    parents: Vec<String>,
}

pub(super) struct TailIndex {
    by_name: FxHashMap<String, Vec<TailEntry>>,
}

impl TailIndex {
    pub(super) fn build(root: &Path, facts: &CheckFactMap) -> Self {
        let mut by_name: FxHashMap<String, Vec<TailEntry>> = FxHashMap::default();
        for (candidate, file_facts) in &facts.ts {
            let has_controls = file_facts
                .nested_controls
                .as_deref()
                .and_then(|value| value.downcast_ref::<FileControls>())
                .is_some();
            if !has_controls {
                continue;
            }
            let rel = relative_slash_path(root, candidate);
            let mut segments = rel.rsplit('/');
            let stem = without_source_extension(segments.next().unwrap_or_default());
            let parents: Vec<String> = segments.map(str::to_owned).collect();
            if let ("index", Some((dir, rest))) = (stem, parents.split_first()) {
                by_name.entry(dir.clone()).or_default().push(TailEntry {
                    file: candidate.clone(),
                    parents: rest.to_vec(),
                });
            }
            by_name.entry(stem.to_owned()).or_default().push(TailEntry {
                file: candidate.clone(),
                parents,
            });
        }
        Self { by_name }
    }

    /// Modules other than `from` sharing the most trailing path segments with `specifier`.
    pub(super) fn matching(&self, from: &Path, specifier: &str) -> Vec<PathBuf> {
        let mut segments = specifier.split('/').rev().filter(|part| !part.is_empty());
        let last = without_source_extension(segments.next().unwrap_or_default());
        let bare = last.trim_start_matches(ALIAS_MARKS);
        let parents: Vec<&str> = segments.collect();
        let names = [Some(last), (bare != last).then_some(bare)];
        let mut best = None;
        let mut matches = Vec::new();
        let mut seen = FxHashSet::default();
        for name in names.into_iter().flatten() {
            let Some(entries) = self.by_name.get(name) else {
                continue;
            };
            for entry in entries {
                if entry.file == from || !seen.insert(entry.file.as_path()) {
                    continue;
                }
                let score = shared_parents(&entry.parents, &parents);
                match best {
                    Some(prev) if score < prev => {}
                    Some(prev) if score == prev => matches.push(entry.file.clone()),
                    _ => {
                        best = Some(score);
                        matches.clear();
                        matches.push(entry.file.clone());
                    }
                }
            }
        }
        matches
    }
}

fn shared_parents(file_parents: &[String], specifier_parents: &[&str]) -> usize {
    file_parents
        .iter()
        .zip(specifier_parents)
        .take_while(|(directory, part)| {
            directory.as_str() == **part
                || directory.as_str() == part.trim_start_matches(ALIAS_MARKS)
        })
        .count()
}

fn without_source_extension(name: &str) -> &str {
    match name.rsplit_once('.') {
        Some((stem, extension)) if TS_JS_EXTENSIONS.contains(&extension) => stem,
        _ => name,
    }
}
