use crate::extract_model::{FileFacts, LocalQueue, ProducerBinding, QueueLibrary};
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
        ProducerBinding::Unknown | ProducerBinding::Flow(_) | ProducerBinding::QueueName(_) => None,
    }
}
