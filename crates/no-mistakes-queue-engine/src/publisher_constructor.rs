//! Resolve constructor identity with the same star, alias and cycle rules as values.
use super::{Import, Project};
use crate::extract_model::{QueueLibrary, WorkerSite};
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use std::path::Path;

#[derive(PartialEq, Eq)]
pub(super) enum Constructor {
    Stream,
    Subscriber,
    Worker(QueueLibrary),
    Other,
    Unknown,
}

impl Constructor {
    pub(super) fn worker(self, pending: &WorkerSite) -> Option<WorkerSite> {
        let library = match self {
            Self::Stream | Self::Other => return None,
            Self::Subscriber => return Some(pending.clone()),
            Self::Worker(library) => Some(library),
            Self::Unknown => None,
        };
        let mut worker = pending.clone();
        worker.library = library;
        // An unknown constructor cannot supply a certain edge, even for add.
        worker.broadcast = library.is_none();
        worker.broadcast_uncertain = library.is_none();
        worker.subjects_unreadable = library.is_none();
        worker.subjects.clear();
        worker.subject_imports.clear();
        Some(worker)
    }

    fn package(source: &str, name: &str) -> Self {
        match (source, name) {
            ("glide-mq", "Broadcast") => Self::Stream,
            ("glide-mq", "BroadcastWorker") => Self::Subscriber,
            (_, "Worker" | "TestWorker") => {
                QueueLibrary::source(source).map_or(Self::Other, Self::Worker)
            }
            _ => Self::Other,
        }
    }
}

impl<R: ImportResolverFacade> Project<'_, R> {
    pub(super) fn constructor(&self, path: &Path, (source, name): &Import) -> Constructor {
        if crate::extract_helpers::is_queue_package(source) {
            return Constructor::package(source, name);
        }
        let Some(target) = self.target(path, source) else {
            return if source.starts_with('.') || self.resolver.matches_paths_alias(source, path) {
                Constructor::Unknown
            } else {
                Constructor::Other
            };
        };
        let (result, packages) = crate::export_origin::package_exports(
            self.files,
            self.resolver,
            self.remapper,
            &target,
            name,
        );
        if result.unresolved || !result.unread.is_empty() {
            return Constructor::Unknown;
        }
        let mut leaves = packages.iter();
        let Some((package, binding)) = leaves.next() else {
            return if result.candidates.is_empty() {
                Constructor::Unknown
            } else {
                Constructor::Other
            };
        };
        if leaves.next().is_some() || !result.candidates.is_empty() {
            return Constructor::Unknown;
        }
        Constructor::package(package, binding)
    }
}
