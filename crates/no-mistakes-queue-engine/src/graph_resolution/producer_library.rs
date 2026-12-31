use crate::extract_model::{FileFacts, LocalQueue, ProducerBinding, ProducerSite, QueueLibrary};
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

fn module_binding_library(file: &FileFacts, binding: &str) -> Option<QueueLibrary> {
    let declaration = file.queue_binding_declarations.get(binding)?;
    file.queue_declaration_libraries.get(declaration).copied()
}

fn imported_library<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    binding: &str,
) -> Option<QueueLibrary> {
    let origin =
        crate::factory_resolve::lookup_queue_origin(facts, resolver, remapper, path, binding)?;
    module_binding_library(facts.get(&origin.path)?, &origin.binding)
}

pub(crate) fn binding_queue_library<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    file: &FileFacts,
    binding: &ProducerBinding,
) -> Option<QueueLibrary> {
    match binding {
        ProducerBinding::Local(declaration) => {
            if let Some(library) = file.queue_declaration_libraries.get(declaration) {
                return Some(*library);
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
        ProducerBinding::Unknown
        | ProducerBinding::Flow(_)
        | ProducerBinding::PossibleFlow(_)
        | ProducerBinding::QueueName(_) => None,
    }
}

pub(super) fn sites<'a, R: ImportResolverFacade>(
    facts: &'a HashMap<PathBuf, FileFacts>,
    resolver: &'a R,
    remapper: &'a dyn crate::PathRemapper,
    path: &'a Path,
    file: &'a FileFacts,
) -> impl Iterator<Item = (&'a ProducerSite, Option<QueueLibrary>, &'a ProducerBinding)> + 'a {
    let resolve = move |site: &'a ProducerSite| {
        let library = binding_queue_library(facts, resolver, remapper, path, file, &site.binding);
        (site, library)
    };
    let glide = file
        .glide_candidates
        .iter()
        .map(resolve)
        .filter_map(|(site, library)| {
            let binding = match library {
                Some(QueueLibrary::GlideMq) => &site.binding,
                Some(QueueLibrary::BullMq) => return None,
                // Even a known queue name cannot prove a Glide-only method sends a job.
                None => &ProducerBinding::Unknown,
            };
            Some((site, library, binding))
        });
    file.producers
        .iter()
        .map(resolve)
        .map(|(site, library)| (site, library, &site.binding))
        .chain(glide)
}
