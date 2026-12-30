//! What unread code could add to an answer about name references. Every query
//! that lists or counts references reports it.
use super::view::View;
use crate::codebase::dependencies::graph::rust_test_facts::BuildTargetGap;
use crate::codebase::dependencies::graph::{FilesByName, ReferenceFacts, RestrictedUses};
use crate::codebase::queries::diagnostics::{QueryDiagnostics, Reason};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Each place in the code that could add a reference, with its message.
pub(super) struct UnreadUses<'a> {
    view: &'a View,
    facts: ReferenceFacts<'a>,
    by_name: FilesByName<'a>,
    restricted: Option<RestrictedUses<'a>>,
    found: BTreeSet<(PathBuf, Option<usize>, String)>,
    python_receivers: BTreeSet<(PathBuf, u32, String)>,
}

impl<'a> UnreadUses<'a> {
    pub(super) fn new(view: &'a View) -> Self {
        let facts = view.as_ref_facts();
        let mut found = BTreeSet::new();
        if let ReferenceFacts::Lang(lang, ..) = &facts {
            for (file, message) in &lang.include_gaps {
                found.insert((file.clone(), None, message.to_string()));
            }
        }
        Self {
            view,
            by_name: facts.files_by_name(),
            restricted: None,
            facts,
            found,
            python_receivers: BTreeSet::new(),
        }
    }

    /// Adds what could use `name` of `file` besides the `known` files. Returns
    /// whether there is any.
    pub(super) fn add(&mut self, file: &Path, name: &str, known: &BTreeSet<PathBuf>) -> bool {
        self.collect(file, name, known, false)
    }

    fn collect(&mut self, file: &Path, name: &str, known: &BTreeSet<PathBuf>, union: bool) -> bool {
        let restricted = self.restricted.as_ref().filter(|_| union);
        let possible = self
            .facts
            .possible_uses(file, name, known, &self.by_name, restricted);
        let has_possible = !possible.is_empty();
        let entries = possible.iter();
        let entries = entries.map(|one| (one.file.clone(), one.line, one.message()));
        self.found.extend(entries);
        let receiver_gap = self.collect_python_receivers(file, name);
        has_possible || receiver_gap || !self.python_gaps().is_empty()
    }

    fn collect_python_receivers(&mut self, file: &Path, name: &str) -> bool {
        let Some((target, matches)) = super::python_receivers::method_matches(self.view, name)
        else {
            return false;
        };
        let mut any = false;
        for use_ in matches.uncertain.iter().filter(|use_| use_.file != file) {
            any = true;
            self.python_receivers
                .insert((use_.file.clone(), use_.line, target.method.clone()));
        }
        any
    }

    fn python_gaps(&self) -> &[(PathBuf, String)] {
        if self.view.frontend() == super::kind::Frontend::Python {
            self.view.sources.python_import_gaps()
        } else {
            &[]
        }
    }

    /// Suggested tests consume only the union of warnings. Other queries
    /// need the answer for each name, even for a previously seen include.
    pub(super) fn add_suggestion(&mut self, file: &Path, name: &str, known: &BTreeSet<PathBuf>) {
        if self.by_name.is_empty() {
            return;
        }
        if self.restricted.is_none() {
            self.restricted = self.facts.restricted_uses(|one| {
                self.found
                    .contains(&(one.file.clone(), one.line, one.message()))
            });
        }
        self.collect(file, name, known, true);
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = (&Path, &str)> {
        let found = self.found.iter();
        found.map(|(file, _, message)| (file.as_path(), message.as_str()))
    }

    fn operational_gaps(&self) -> QueryDiagnostics {
        use crate::codebase::lang_frontends::source_text::{SourceLanguage, SERVICE_ANALYSIS};
        let view = self.view;
        let mut errors = view
            .sources
            .unread_sources(|_, lang| lang == SourceLanguage::Php);
        let mut entries: Vec<_> = view
            .unread_files()
            .into_iter()
            .map(|file| {
                let message = errors
                    .remove(&file)
                    .filter(|msg| msg.starts_with(SERVICE_ANALYSIS))
                    .unwrap_or_else(|| "Configured language file could not be read".into());
                (
                    super::load::rel(&file, &view.root),
                    Reason::OperationalError,
                    message,
                )
            })
            .collect();
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        entries.dedup_by(|a, b| a.0 == b.0);
        QueryDiagnostics::from_entries(entries)
    }

    /// Together with the files that could not be read at all.
    pub(super) fn diagnostics(&self) -> QueryDiagnostics {
        let view = self.view;
        let mut gaps = self.operational_gaps();
        for (file, gap) in view.build_target_gaps() {
            let reason = match gap {
                BuildTargetGap::ParseError => Reason::ParseError,
                BuildTargetGap::UnjudgeableInclude | BuildTargetGap::MissingInclude => {
                    Reason::UnreadInclude
                }
            };
            gaps.record_gap(
                &file,
                &view.root,
                reason,
                gap.diagnostic_message().to_string(),
            );
        }
        for (file, message) in self.python_gaps() {
            gaps.record_gap(file, &view.root, Reason::MissingFacts, message.clone());
        }
        gaps.record_python_receivers(
            self.python_receivers
                .iter()
                .map(|(file, line, method)| (file.as_path(), *line, method.as_str())),
            &view.root,
        );
        for (file, message) in self.iter() {
            gaps.record_unread_include(file, &view.root, message.to_string());
        }
        gaps
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
