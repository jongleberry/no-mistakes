//! Whether an unread file can change a queue answer: it names a queue, or a file
//! that was read takes a queue from it. Only the policies are judged this way:
//! with producer or worker globs every unread file counts.
use super::super::extract::FileFacts;
use super::super::test_scope::ConfiguredTestScope;
use crate::codebase::check_facts::{quoted_specifiers, CheckFactMap, QUEUE_PACKAGES};
use crate::codebase::ts_resolver::ImportResolverFacade;
use crate::codebase::ts_source::FrozenPathRemapper;
use crate::config::v2::NoMistakesConfig;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

mod references;
use references::{import_source, queue_references};

pub(super) struct Relevance<'a, R> {
    root: &'a Path,
    facts: &'a HashMap<PathBuf, FileFacts>,
    resolver: &'a R,
    remapper: FrozenPathRemapper,
    tests: &'a ConfiguredTestScope,
    callees: Vec<String>,
    queue_names: Vec<String>,
    /// Unread files that a file with queue code takes a queue from.
    read_from: BTreeSet<PathBuf>,
}

impl<'a, R: ImportResolverFacade> Relevance<'a, R> {
    pub(super) fn new(
        root: &'a Path,
        config: &NoMistakesConfig,
        (shared, facts): (&CheckFactMap, &'a HashMap<PathBuf, FileFacts>),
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
            callees: configured_callees(config),
            queue_names: configured_queue_names(config),
            read_from: BTreeSet::new(),
        };
        relevance.read_from = relevance.unread_queue_sources(shared, &unread);
        relevance
    }

    pub(super) fn can_change(&self, path: &Path, source: &str) -> bool {
        // The policies do not judge test files.
        self.read_from.contains(path)
            || !self.tests.is_match(self.root, path)
                && (self.names_a_queue(source) || self.imports_a_queue(path, source))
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
            .any(|file| {
                // An importer picks its own name for a default export.
                references::exports_a_default_queue(file)
                    || file
                        .queue_exports
                        .keys()
                        .any(|name| contains_word(source, name))
            })
    }

    fn resolve(&self, specifier: &str, importer: &Path) -> Option<PathBuf> {
        self.remapper
            .remap(&self.resolver.resolve(specifier, importer)?)
    }

    fn unread_queue_sources(
        &self,
        shared: &CheckFactMap,
        unread: &BTreeSet<PathBuf>,
    ) -> BTreeSet<PathBuf> {
        // Resolution consumes imported names. Borrow their original values only
        // for the selected files. Synthetic glob diagnostics have no source.
        self.facts
            .keys()
            .filter(|path| !self.tests.is_match(self.root, path))
            .filter_map(|path| Some((path, shared.ts.get(path)?.ts.queue_project.as_ref()?)))
            .flat_map(|(path, file)| {
                queue_references(file)
                    .into_iter()
                    .flat_map(|name| self.unread_origin(path, file, name, unread))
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
    ) -> Vec<PathBuf> {
        let Some((specifier, imported)) = import_source(file, name) else {
            return Vec::new();
        };
        let Some(target) = self.resolve(&specifier, path) else {
            return Vec::new();
        };
        let followed = no_mistakes_queue_engine::follow_export(
            self.facts,
            self.resolver,
            &ExportRemap(&self.remapper),
            &target,
            &imported,
            no_mistakes_queue_engine::FollowKind::Value,
        );
        match followed.end {
            Some(no_mistakes_queue_engine::ExportEnd::NoFacts { file }) => {
                let files = if followed.unread.is_empty() {
                    vec![file]
                } else {
                    followed.unread
                };
                files
                    .into_iter()
                    .filter(|file| unread.contains(file))
                    .collect()
            }
            Some(no_mistakes_queue_engine::ExportEnd::Origin(_)) | None => Vec::new(),
        }
    }
}

struct ExportRemap<'a>(&'a FrozenPathRemapper);

impl no_mistakes_queue_engine::PathRemapper for ExportRemap<'_> {
    fn remap(&self, path: &Path) -> Option<PathBuf> {
        self.0.remap(path)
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

fn contains_word(source: &str, word: &str) -> bool {
    let part_of_name = |char: char| char.is_alphanumeric() || matches!(char, '_' | '$');
    source.match_indices(word).any(|(start, _)| {
        !source[..start].ends_with(part_of_name)
            && !source[start + word.len()..].starts_with(part_of_name)
    })
}
