use crate::extract_model::{FileFacts, LocalQueue, ProducerBinding, ProducerSite, QueueLibrary};
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

struct Receiver {
    library: QueueLibrary,
    broadcast: bool,
}

fn receiver(file: &FileFacts, declaration: &u32) -> Option<Receiver> {
    Some(Receiver {
        library: *file.queue_declaration_libraries.get(declaration)?,
        broadcast: file.broadcast_declarations.contains(declaration),
    })
}

fn module_binding_library(file: &FileFacts, binding: &str) -> Option<Receiver> {
    let declaration = file.queue_binding_declarations.get(binding)?;
    receiver(file, declaration)
}

fn imported_library<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    binding: &str,
) -> Option<Receiver> {
    let origin =
        crate::factory_resolve::lookup_queue_origin(facts, resolver, remapper, path, binding)?;
    module_binding_library(facts.get(&origin.path)?, &origin.binding)
}

fn binding_receiver<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    file: &FileFacts,
    binding: &ProducerBinding,
) -> Option<Receiver> {
    match binding {
        ProducerBinding::Local(declaration) => {
            if let Some(found) = receiver(file, declaration) {
                return Some(found);
            }
            match file.queue_declarations.get(declaration) {
                Some(LocalQueue::ImportedQueue(imported)) => {
                    imported_library(facts, resolver, remapper, path, imported)
                }
                _ => None,
            }
        }
        ProducerBinding::Named(name) => {
            if file.queue_binding_declarations.contains_key(name) {
                return module_binding_library(file, name);
            }
            imported_library(facts, resolver, remapper, path, name)
        }
        ProducerBinding::Unknown | ProducerBinding::Flow(_) | ProducerBinding::QueueName(_) => None,
    }
}

pub(crate) fn binding_queue_library<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    file: &FileFacts,
    binding: &ProducerBinding,
) -> Option<QueueLibrary> {
    binding_receiver(facts, resolver, remapper, path, file, binding)
        .map(|receiver| receiver.library)
}

// An unreadable relative import or configured factory can still hide a Broadcast.
fn plausible<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    binding: &ProducerBinding,
) -> bool {
    use crate::export_origin::{follow_export_candidates, ExportEnd, FollowKind};
    let file = &facts[path];
    let name = match binding {
        ProducerBinding::Named(name) => name,
        ProducerBinding::Local(at) if file.broadcast_types.contains(at) => return true,
        ProducerBinding::Local(at) if file.publish_results.contains_key(at) => {
            return possible_result(facts, resolver, remapper, path, *at, false);
        }
        ProducerBinding::Local(at) => match file.queue_declarations.get(at) {
            Some(LocalQueue::ImportedQueue(name)) => name,
            Some(_) => return true,
            None => return file.unnamed_factory_queues.contains_key(at),
        },
        _ => return false,
    };
    let Some((source, imported)) = crate::export_origin::imported_binding(file, name) else {
        return false;
    };
    let Some(target) = resolver
        .resolve(source, path)
        .and_then(|file| remapper.remap(&file))
    else {
        return source.starts_with("./") || source.starts_with("../");
    };
    let followed = follow_export_candidates(
        facts,
        resolver,
        remapper,
        &target,
        imported,
        FollowKind::Value,
    );
    match followed.followed.end {
        Some(ExportEnd::Origin(origin)) => {
            let file = &facts[&origin.file];
            file.publishers
                .exports
                .get(&origin.binding)
                .is_some_and(|id| file.broadcast_types.contains(id))
                || file
                    .queue_binding_declarations
                    .contains_key(&origin.binding)
                || file
                    .exported_publish_results
                    .get(&origin.binding)
                    .is_some_and(|&(at, part)| {
                        possible_result(facts, resolver, remapper, &origin.file, at, part)
                    })
        }
        Some(ExportEnd::NoFacts { .. }) => true,
        None => followed.unresolved,
    }
}

pub(super) fn sites<'a, R: ImportResolverFacade>(
    facts: &'a HashMap<PathBuf, FileFacts>,
    resolver: &'a R,
    remapper: &'a dyn crate::PathRemapper,
    path: &'a Path,
    file: &'a FileFacts,
) -> impl Iterator<Item = (&'a ProducerSite, Option<QueueLibrary>, &'a ProducerBinding)> + 'a {
    file.producers.iter().filter_map(move |site| {
        let receiver = binding_receiver(facts, resolver, remapper, path, file, &site.binding);
        if site.broadcast_publish
            && !receiver.as_ref().map_or_else(
                || plausible(facts, resolver, remapper, path, &site.binding),
                |found| found.broadcast,
            )
        {
            return None;
        }
        let library = receiver.map(|found| found.library).or_else(|| {
            if !matches!(site.binding, ProducerBinding::QueueName(_))
                || file.returned.resolved.is_empty()
            {
                return None;
            }
            *file
                .returned
                .resolved
                .get(&(site.line, site.binding.clone(), site.job.clone()?))?
        });
        // Only a proven Glide receiver can publish a Glide-only method.
        let binding = match (site.glide_only, library) {
            (true, Some(QueueLibrary::BullMq)) => return None,
            (true, None) => &ProducerBinding::Unknown,
            _ => &site.binding,
        };
        Some((site, library, binding))
    })
}

fn possible_result<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    at: u32,
    destructured: bool,
) -> bool {
    let file = &facts[path];
    let (source, export) = &file.publish_results[&at];
    let Some(source) = source else {
        // A factory returning a container need not return a Broadcast itself.
        return destructured || file.broadcast_factories.contains(export);
    };
    crate::publishers::possible_imported_result(
        facts,
        resolver,
        remapper,
        path,
        source,
        export,
        destructured,
    )
}
