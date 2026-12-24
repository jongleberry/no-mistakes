//! Whether an unread file can change a queue answer: it names a queue, or a file
//! that was read takes a queue from it.
use super::super::extract::FileFacts;
use super::super::globs::topology_globs;
use super::super::test_scope::ConfiguredTestScope;
use super::super::{extract_model::LocalQueue, relative_string};
use crate::codebase::check_facts::{quoted_specifiers, QUEUE_PACKAGES};
use crate::codebase::ts_resolver::ImportResolverFacade;
use crate::codebase::ts_source::FrozenPathRemapper;
use crate::config::v2::NoMistakesConfig;
use globset::GlobSet;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

mod references;
use references::{import_sources, queue_references};

pub(super) struct Relevance<'a, R> {
    root: &'a Path,
    facts: &'a HashMap<PathBuf, FileFacts>,
    resolver: &'a R,
    remapper: FrozenPathRemapper,
    tests: &'a ConfiguredTestScope,
    /// Producer and worker globs. `None` when only the policies run.
    topology: Option<GlobSet>,
    callees: Vec<String>,
    queue_names: Vec<String>,
    /// Unread files that a file with queue code takes a queue from.
    read_from: BTreeSet<PathBuf>,
}

impl<'a, R: ImportResolverFacade> Relevance<'a, R> {
    pub(super) fn new(
        root: &'a Path,
        config: &NoMistakesConfig,
        facts: &'a HashMap<PathBuf, FileFacts>,
        unread: BTreeSet<PathBuf>,
        (resolver, tests): (&'a R, &'a ConfiguredTestScope),
    ) -> Self {
        let remapper =
            FrozenPathRemapper::from_paths(facts.keys().cloned().chain(unread.iter().cloned()));
        let mut relevance = Self {
            root,
            facts,
            resolver,
            remapper,
            tests,
            topology: topology_globs(config),
            callees: configured_callees(config),
            queue_names: configured_queue_names(config),
            read_from: BTreeSet::new(),
        };
        relevance.read_from = relevance.unread_queue_sources(&unread);
        relevance
    }

    pub(super) fn can_change(&self, path: &Path, source: &str) -> bool {
        if self.read_from.contains(path)
            || self
                .topology
                .as_ref()
                .is_some_and(|globs| globs.is_match(relative_string(self.root, path)))
        {
            return true;
        }
        // The policies do not judge test files.
        if self.topology.is_none() && self.tests.is_match(self.root, path) {
            return false;
        }
        self.names_a_queue(source) || self.imports_a_queue(path, source)
    }

    fn names_a_queue(&self, source: &str) -> bool {
        QUEUE_PACKAGES.iter().any(|name| source.contains(name))
            || self.callees.iter().any(|name| contains_word(source, name))
            || self.queue_names.iter().any(|name| {
                ['"', '\'', '`']
                    .iter()
                    .any(|quote| source.contains(&format!("{quote}{name}{quote}")))
            })
    }

    fn imports_a_queue(&self, path: &Path, source: &str) -> bool {
        quoted_specifiers(source)
            .filter_map(|specifier| self.facts.get(&self.resolve(specifier, path)?))
            .flat_map(|file| file.queue_exports.keys())
            // An importer picks its own name for a default export.
            .any(|name| name == "default" || contains_word(source, name))
    }

    fn resolve(&self, specifier: &str, importer: &Path) -> Option<PathBuf> {
        self.remapper
            .remap(&self.resolver.resolve(specifier, importer)?)
    }

    fn unread_queue_sources(&self, unread: &BTreeSet<PathBuf>) -> BTreeSet<PathBuf> {
        self.facts
            .iter()
            .filter(|(path, _)| !self.tests.is_match(self.root, path))
            .flat_map(|(path, file)| {
                queue_references(file)
                    .into_iter()
                    .filter_map(|name| self.unread_origin(path, file, name, unread))
            })
            .collect()
    }

    /// Follow an imported name to an unread file. A file that was read and
    /// declares the name ends the search.
    fn unread_origin(
        &self,
        path: &Path,
        file: &FileFacts,
        name: &str,
        unread: &BTreeSet<PathBuf>,
    ) -> Option<PathBuf> {
        let mut found = None;
        let mut visited = HashSet::new();
        let mut pending = import_sources(file, name)
            .into_iter()
            .map(|(specifier, imported)| (path.to_path_buf(), specifier, imported))
            .collect::<Vec<_>>();
        while let Some((importer, specifier, name)) = pending.pop() {
            let Some(target) = self.resolve(&specifier, &importer) else {
                continue;
            };
            if !visited.insert((target.clone(), name.clone())) {
                continue;
            }
            if unread.contains(&target) {
                found.get_or_insert(target);
                continue;
            }
            let Some(file) = self.facts.get(&target) else {
                continue;
            };
            if references::declares(file, &name) {
                return None;
            }
            pending.extend(
                references::forwarded(file, &name)
                    .into_iter()
                    .map(|(specifier, imported)| (target.clone(), specifier, imported)),
            );
        }
        found
    }
}

fn configured_callees(config: &NoMistakesConfig) -> Vec<String> {
    let roles = config.queue_factory_roles();
    let mut names = config.queues.factories.queue_names();
    names.extend(roles.queue.into_iter().map(|factory| factory.callee));
    names.extend(roles.enqueue.into_iter().map(|factory| factory.callee));
    names.extend(roles.worker.into_iter().map(|factory| factory.callee));
    names.extend(
        roles
            .job_scheduler
            .into_iter()
            .map(|factory| factory.callee),
    );
    names.extend(config.queues.single_flight.values().flatten().cloned());
    names.retain(|name| !name.is_empty());
    names
}

fn configured_queue_names(config: &NoMistakesConfig) -> Vec<String> {
    let enqueue = config.queue_factory_roles().enqueue;
    let by_queue = config.queues.required_job_options_by_queue.keys();
    enqueue
        .into_iter()
        .filter_map(|factory| factory.queue_name)
        .chain(by_queue.cloned())
        .collect()
}

/// Queue names that a `Queue` in this file defines.
pub(super) fn defined_queue_names(file: &FileFacts) -> impl Iterator<Item = &str> {
    let declared = file.queue_declarations.values();
    file.queue_bindings
        .values()
        .map(String::as_str)
        .chain(declared.filter_map(|queue| match queue {
            LocalQueue::Known(name) => Some(name.as_str()),
            LocalQueue::ImportedName(_) | LocalQueue::ImportedQueue(_) => None,
        }))
}

fn contains_word(source: &str, word: &str) -> bool {
    let part_of_name = |char: char| char.is_alphanumeric() || matches!(char, '_' | '$');
    source.match_indices(word).any(|(start, _)| {
        !source[..start].ends_with(part_of_name)
            && !source[start + word.len()..].starts_with(part_of_name)
    })
}
