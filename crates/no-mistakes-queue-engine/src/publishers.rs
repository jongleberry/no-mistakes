//! Trace only dependencies reachable from a publish receiver.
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
}

pub(crate) fn possible<R: ImportResolverFacade>(
    files: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn PathRemapper,
    path: &Path,
    root: Source,
) -> bool {
    let project = Project {
        files,
        resolver,
        remapper,
    };
    let mut pending = vec![(path.to_owned(), root)];
    let mut seen = std::collections::HashSet::new();
    while let Some(item) = pending.pop() {
        if !seen.insert(item.clone()) {
            continue;
        }
        let (path, value) = item;
        let file = &files[&path];
        let values = match value {
            Source::Broadcast | Source::Unknown => return true,
            Source::Binding(id) => {
                if file.broadcast_types.contains(&id) || file.broadcast_declarations.contains(&id) {
                    return true;
                }
                file.publishers.values.get(&id)
            }
            Source::Factory(name) => file.publishers.returns.get(&name),
            Source::Constructor(import) => {
                if project.constructor(&path, &import, "Broadcast") != Some(false) {
                    return true;
                }
                continue;
            }
            Source::Imported((source, name), call) => {
                let Some(target) = project.target(&path, &source) else {
                    if source.starts_with('.') || resolver.matches_paths_alias(&source, &path) {
                        return true;
                    }
                    continue;
                };
                let result = crate::export_origin::follow_export_candidates(
                    files,
                    resolver,
                    remapper,
                    &target,
                    &name,
                    FollowKind::Value,
                );
                if result.unresolved
                    || !result.unread.is_empty()
                    || matches!(result.followed.end, Some(ExportEnd::NoFacts { .. }))
                {
                    return true;
                }
                for origin in result.candidates {
                    if call {
                        pending.push((origin.file, Source::Factory(origin.binding)));
                    } else if let Some(id) =
                        files[&origin.file].publishers.exports.get(&origin.binding)
                    {
                        pending.push((origin.file, Source::Binding(*id)));
                    }
                }
                continue;
            }
        };
        if let Some(values) = values {
            pending.extend(values.iter().cloned().map(|v| (path.clone(), v)));
        }
    }
    false
}

pub(crate) fn resolve<R: ImportResolverFacade>(
    facts: &mut HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn PathRemapper,
) {
    // Only a package re-export can make a local constructor a Glide class.
    if !facts.values().any(|file| {
        let glide = |source: &str, name: &str| {
            source == "glide-mq" && matches!(name, "Broadcast" | "BroadcastWorker")
        };
        file.export_from.values().any(|(s, n)| glide(s, n))
            || file.star_exports.iter().any(|s| s == "glide-mq")
            || file.imports.iter().any(|i| glide(&i.source, &i.imported))
    }) {
        return;
    }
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
}
