//! Suppress only presentation of a forwarding site with a recorded consumer.
//! The unresolved worker remains evidence for unmatched-producer abstentions.
use crate::extract::FileFacts;
use crate::file_scope::file_in_scope;
use crate::namespace_lookup::NamespaceLookup;
use crate::{InternalProducer, InternalWorker, PathRemapper, QueueSide, TestScopeMatcher};
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

// A file can call a sender without forwarding a configured factory.
// Allocate the forwarding maps only when the visitor records such evidence.
#[derive(Clone, Debug, Default)]
pub(crate) struct ForwardingSites(Option<Box<ForwardingData>>);

impl std::ops::Deref for ForwardingSites {
    type Target = ForwardingData;

    fn deref(&self) -> &Self::Target {
        static EMPTY: std::sync::LazyLock<ForwardingData> =
            std::sync::LazyLock::new(Default::default);
        self.0.as_deref().unwrap_or(&EMPTY)
    }
}

impl std::ops::DerefMut for ForwardingSites {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.0.get_or_insert_default()
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct ForwardingData {
    pub(crate) producers: HashMap<usize, String>,
    // Constructor ownership is independent of whether forwarding can be suppressed.
    pub(crate) constructors: HashMap<usize, String>,
    pub(crate) workers: HashMap<usize, String>,
    // These modules can expose factories without a named binding.
    pub(crate) namespace_sources: Vec<String>,
    pub(crate) ordinary_exports: HashSet<String>,
    pub(crate) namespace_exports: HashMap<String, String>,
    pub(crate) queue_namespaces: HashSet<String>,
    pub(crate) namespace_calls: Vec<(usize, String, NamespaceLookup)>,
    pub(crate) namespace_aliases: Vec<(oxc_span::Span, String, String)>,
    pub(crate) uses: HashMap<String, Uses>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Uses {
    pub(crate) calls: usize,
    pub(crate) references: usize,
}

pub(crate) type Files = HashMap<PathBuf, FileFacts>;

pub(crate) fn visible_worker(facts: &Files, worker: &InternalWorker) -> bool {
    worker.queue.is_some()
        || !facts
            .get(&worker.site.file)
            .is_some_and(|file| file.forwarding.workers.contains_key(&worker.site.line))
}

pub(crate) fn visible_producer(facts: &Files, producer: &InternalProducer) -> bool {
    producer.queue.is_some()
        || !facts
            .get(&producer.site.file)
            .is_some_and(|file| file.forwarding.producers.contains_key(&producer.site.line))
}

pub(crate) fn resolve<R: ImportResolverFacade>(
    root: &Path,
    facts: &mut Files,
    resolver: &R,
    remapper: &dyn PathRemapper,
    scope: &dyn TestScopeMatcher,
) {
    let mut candidates = HashSet::new();
    for file in facts.values() {
        let sites = &file.forwarding;
        candidates.extend(
            sites
                .workers
                .values()
                .chain(sites.producers.values())
                .cloned(),
        );
    }
    if candidates.is_empty() {
        return;
    }
    let mut worker_calls = HashMap::<PathBuf, HashSet<String>>::new();
    let mut enqueue_calls = HashMap::<PathBuf, HashSet<String>>::new();
    let mut blocked = HashSet::new();
    let mut uncertain = HashMap::<PathBuf, HashSet<String>>::new();
    for (path, file) in facts.iter() {
        let target = |source: &str| {
            resolver
                .resolve(source, path)
                .and_then(|p| remapper.remap(&p))
        };
        // A namespace or barrel can expose another spelling that the
        // configured named-import matcher does not follow.
        for source in file
            .namespace_imports
            .values()
            .chain(&file.star_exports)
            .chain(&file.forwarding.namespace_sources)
        {
            blocked.extend(target(source));
        }
        for (source, imported) in file.export_from.values() {
            if candidates.contains(imported) {
                if let Some(owner) = target(source) {
                    uncertain.entry(owner).or_default().insert(imported.clone());
                }
            }
        }
        for import in &file.imports {
            if !candidates.contains(&import.imported) {
                continue;
            }
            if let Some(owner) = target(&import.source) {
                if file
                    .forwarding
                    .uses
                    .get(&import.local)
                    .is_some_and(|usage| usage.calls > 0 && usage.calls == usage.references)
                    && !reexported(file, &import.local)
                {
                    // A hidden call neither covers the wrapper nor invalidates
                    // a visible named call from another file.
                    if file_in_scope(root, path, QueueSide::Workers, scope) {
                        worker_calls
                            .entry(owner.clone())
                            .or_default()
                            .insert(import.imported.clone());
                    }
                    if file_in_scope(root, path, QueueSide::Enqueues, scope) {
                        enqueue_calls
                            .entry(owner)
                            .or_default()
                            .insert(import.imported.clone());
                    }
                } else {
                    uncertain
                        .entry(owner)
                        .or_default()
                        .insert(import.imported.clone());
                }
            }
        }
    }
    for (path, file) in facts {
        if file.forwarding.workers.is_empty() && file.forwarding.producers.is_empty() {
            continue;
        }
        let mut sites = std::mem::take(&mut *file.forwarding);
        let proven = |name: &str, calls: Option<&HashSet<String>>| {
            !blocked.contains(path)
                && !sites.uses.contains_key(name)
                && !uncertain.get(path).is_some_and(|set| set.contains(name))
                && !reexported(file, name)
                && calls.is_some_and(|set| set.contains(name))
        };
        retain_unique(
            &mut sites.workers,
            file.workers.iter().map(|w| w.line),
            |name| proven(name, worker_calls.get(path)),
        );
        retain_unique(
            &mut sites.producers,
            file.producers.iter().map(|p| p.line),
            |name| proven(name, enqueue_calls.get(path)),
        );
        *file.forwarding = sites;
    }
}

fn reexported(file: &FileFacts, name: &str) -> bool {
    file.reexports.iter().any(|(_, local)| local == name)
        || file
            .exported_initializers
            .values()
            .any(|local| local == name)
        || file.default_export_alias.as_deref() == Some(name)
}

// The diagnostic key is a file, line and role. A second operation on that
// same line must not lose its warning along with the forwarding expression.
fn retain_unique(
    sites: &mut HashMap<usize, String>,
    lines: impl Iterator<Item = usize>,
    proven: impl Fn(&str) -> bool,
) {
    let mut seen = HashSet::new();
    for line in lines {
        if !seen.insert(line) {
            sites.remove(&line);
        }
    }
    sites.retain(|_, name| proven(name));
}
