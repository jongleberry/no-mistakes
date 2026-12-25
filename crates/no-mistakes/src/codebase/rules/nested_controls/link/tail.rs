//! Tail matching for unresolved loads and indirect alias/namespace routes.

use super::escaped::Found;
use super::unresolved::Resolve;
use super::{Key, Link};
use crate::codebase::rules::nested_controls::extract::{Export, Loaded};
use crate::codebase::ts_source::{relative_slash_path, TS_JS_EXTENSIONS};
use crate::fx::FxHashSet;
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
        let mut segments = specifier.split('/').rev().filter(|part| !part.is_empty());
        let last = without_source_extension(segments.next().unwrap_or_default());
        let bare = last.trim_start_matches(ALIAS_MARKS);
        let parents: Vec<&str> = segments.collect();
        let mut best = None;
        let mut matches = Vec::new();
        for candidate in self.facts.ts.keys() {
            if candidate == from || self.file(candidate).is_none() {
                continue;
            }
            let rel = match self.root {
                Some(root) => relative_slash_path(root, candidate),
                None => candidate.to_string_lossy().replace('\\', "/"),
            };
            let mut file_segments = rel.rsplit('/');
            let stem = without_source_extension(file_segments.next().unwrap_or_default());
            let file_parents: Vec<&str> = file_segments.collect();
            let dir = (stem == "index")
                .then(|| file_parents.split_first())
                .flatten();
            let stem_match = stem == last || stem == bare;
            let dir_match = dir.is_some_and(|(d, _)| *d == last || *d == bare);
            let score = if dir_match {
                dir.map(|(_, rest)| shared_parents(rest, &parents))
            } else if stem_match {
                Some(shared_parents(&file_parents, &parents))
            } else {
                None
            };
            let Some(score) = score else {
                continue;
            };
            match best {
                Some(prev) if score < prev => {}
                Some(prev) if score == prev => matches.push(candidate.clone()),
                _ => {
                    best = Some(score);
                    matches.clear();
                    matches.push(candidate.clone());
                }
            }
        }
        matches
    }

    pub(super) fn local_import<'b>(
        &'b self,
        file: &Path,
        name: &str,
        seen: &mut FxHashSet<Key>,
    ) -> Option<(&'b str, &'b str)> {
        if !seen.insert((file.to_path_buf(), format!("~{name}"))) {
            return None;
        }
        let facts = self.file(file)?;
        if let Some((specifier, imported)) = facts.imports.get(name) {
            return Some((specifier.as_str(), imported.as_str()));
        }
        let alias = facts.aliases.get(name)?;
        self.local_import(file, alias, seen)
    }

    pub(super) fn local_unresolved(
        &self,
        file: &Path,
        name: &str,
        seen: &mut FxHashSet<Key>,
    ) -> Option<String> {
        let (specifier, imported) = self.local_import(file, name, seen)?;
        self.follow_unresolved(file, specifier, imported, seen)
    }

    pub(super) fn namespace_unresolved(
        &self,
        file: &Path,
        namespace: &str,
        member: &str,
        seen: &mut FxHashSet<Key>,
    ) -> Option<String> {
        if !seen.insert((file.to_path_buf(), format!("*{namespace}"))) {
            return None;
        }
        let facts = self.file(file)?;
        let (specifier, imported) = match facts.exports.get(namespace) {
            Some(Export::Namespace(specifier)) => {
                return match self.resolve_status(file, specifier) {
                    Resolve::Unresolved => (member != "*").then(|| member.to_owned()),
                    Resolve::File(module) => self.barrel_unresolved(&module, member, seen),
                    Resolve::External => None,
                };
            }
            Some(Export::From(specifier, imported)) => (specifier.as_str(), imported.as_str()),
            Some(Export::Local(local)) => self.local_import(file, local, seen)?,
            None => {
                return facts.stars.iter().find_map(|specifier| {
                    match self.resolve_status(file, specifier) {
                        Resolve::Unresolved => (member != "*").then(|| member.to_owned()),
                        Resolve::File(module) => {
                            self.namespace_unresolved(&module, namespace, member, seen)
                        }
                        Resolve::External => None,
                    }
                });
            }
        };
        match self.resolve_status(file, specifier) {
            Resolve::Unresolved => (member != "*").then(|| member.to_owned()),
            Resolve::File(module) if imported == "*" => {
                self.barrel_unresolved(&module, member, seen)
            }
            Resolve::File(module) => self.namespace_unresolved(&module, imported, member, seen),
            Resolve::External => None,
        }
    }
}

fn shared_parents(file_parents: &[&str], specifier_parents: &[&str]) -> usize {
    file_parents
        .iter()
        .zip(specifier_parents)
        .take_while(|(directory, part)| {
            *directory == *part || **directory == part.trim_start_matches(ALIAS_MARKS)
        })
        .count()
}

fn without_source_extension(name: &str) -> &str {
    match name.rsplit_once('.') {
        Some((stem, extension)) if TS_JS_EXTENSIONS.contains(&extension) => stem,
        _ => name,
    }
}
