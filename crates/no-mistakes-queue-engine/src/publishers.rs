//! A publisher may flow through multiple bindings and factory returns. Propagate
//! possibility monotonically, without inventing a stream name for those paths.
use crate::extract_model::{FileFacts, LocalQueue, QueueLibrary};
use crate::{ExportEnd, FollowKind, PathRemapper};
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

#[path = "publisher_constructor.rs"]
mod constructor;

pub(crate) type Import = (String, String);
#[path = "publisher_evidence.rs"]
mod evidence;
pub(crate) use evidence::{Evidence, Source, Stream};

struct Project<'a, R> {
    files: &'a HashMap<PathBuf, FileFacts>,
    resolver: &'a R,
    remapper: &'a dyn PathRemapper,
}
impl<R: ImportResolverFacade> Project<'_, R> {
    fn target(&self, path: &Path, source: &str) -> Option<PathBuf> {
        self.resolver
            .resolve(source, path)
            .and_then(|p| self.remapper.remap(&p))
    }

    fn imported(
        &self,
        path: &Path,
        source: &str,
        name: &str,
        call: bool,
        destructured: bool,
    ) -> bool {
        let Some(target) = self.target(path, source) else {
            return source.starts_with('.') || self.resolver.matches_paths_alias(source, path);
        };
        let result = crate::export_origin::follow_export_candidates(
            self.files,
            self.resolver,
            self.remapper,
            &target,
            name,
            FollowKind::Value,
        );
        destructured
            || result.unresolved
            || !result.unread.is_empty()
            || matches!(result.followed.end, Some(ExportEnd::NoFacts { .. }))
            || result.candidates.iter().any(|o| {
                let file = &self.files[&o.file];
                if call {
                    file.broadcast_factories.contains(&o.binding)
                } else {
                    file.publishers
                        .exports
                        .get(&o.binding)
                        .is_some_and(|id| file.broadcast_types.contains(id))
                }
            })
    }

    fn possible(&self, path: &Path, value: &Source) -> bool {
        let file = &self.files[path];
        match value {
            Source::Broadcast | Source::Unknown => true,
            Source::Binding(id) => {
                file.broadcast_types.contains(id) || file.broadcast_declarations.contains(id)
            }
            Source::Factory(name) => file.broadcast_factories.contains(name),
            Source::Constructor(import) => {
                self.constructor(path, import, "Broadcast").unwrap_or(true)
            }
            Source::Imported((source, name), call) => {
                self.imported(path, source, name, *call, false)
            }
        }
    }
}

pub(crate) fn resolve<R: ImportResolverFacade>(
    facts: &mut HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn PathRemapper,
) {
    let project = Project {
        files: facts,
        resolver,
        remapper,
    };
    let mut streams = Vec::new();
    let mut workers = Vec::new();
    for (path, file) in facts.iter() {
        for stream in &file.publishers.streams {
            if project.constructor(path, &stream.import, "Broadcast") == Some(true) {
                streams.push((
                    path.clone(),
                    stream.id,
                    stream.binding.clone(),
                    stream.name.clone(),
                ));
            }
        }
        for (_, import, worker) in &file.publishers.workers {
            if project.constructor(path, import, "BroadcastWorker") == Some(true) {
                workers.push((path.clone(), worker.clone()));
            }
        }
    }
    for (path, id, binding, stream) in streams {
        let file = facts.get_mut(&path).unwrap();
        file.broadcast_declarations.insert(id);
        file.queue_declaration_libraries
            .insert(id, QueueLibrary::GlideMq);
        if let Some(name) = binding {
            file.queue_binding_declarations.insert(name.clone(), id);
            if let Some(stream) = &stream {
                file.queue_bindings.insert(name.clone(), stream.clone());
                if file.exported_values.contains(&name) {
                    file.queue_exports.insert(name, stream.clone());
                }
            }
        }
        if let Some(stream) = stream {
            file.queue_declarations
                .insert(id, LocalQueue::Known(stream));
        }
    }
    for (path, worker) in workers {
        facts.get_mut(&path).unwrap().workers.push(worker);
    }
    if !facts
        .values()
        .any(|file| file.producers.iter().any(|p| p.broadcast_publish))
    {
        return;
    }
    loop {
        let project = Project {
            files: facts,
            resolver,
            remapper,
        };
        let mut bindings = Vec::new();
        let mut functions = Vec::new();
        for (path, file) in facts.iter() {
            for (id, values) in &file.publishers.values {
                if !file.broadcast_types.contains(id)
                    && values.iter().any(|v| project.possible(path, v))
                {
                    bindings.push((path.clone(), *id));
                }
            }
            for (name, values) in &file.publishers.returns {
                if !file.broadcast_factories.contains(name)
                    && values.iter().any(|v| project.possible(path, v))
                {
                    functions.push((path.clone(), name.clone()));
                }
            }
        }
        if bindings.is_empty() && functions.is_empty() {
            break;
        }
        for (path, id) in bindings {
            facts.get_mut(&path).unwrap().broadcast_types.insert(id);
        }
        for (path, name) in functions {
            facts
                .get_mut(&path)
                .unwrap()
                .broadcast_factories
                .insert(name);
        }
    }
}

pub(crate) fn possible_imported_result<R: ImportResolverFacade>(
    files: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn PathRemapper,
    path: &Path,
    source: &str,
    export: &str,
    destructured: bool,
) -> bool {
    Project {
        files,
        resolver,
        remapper,
    }
    .imported(path, source, export, true, destructured)
}
