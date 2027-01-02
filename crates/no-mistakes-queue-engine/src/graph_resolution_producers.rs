use super::{FileFacts, ImportResolverFacade, QueueKey};
use crate::extract_model::{JobIdQueue, LocalQueue, ProducerBinding};
use crate::factory_resolve::follow::{lookup_export, Want};
use crate::graph_model::InternalProducer;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub(crate) fn resolve_producers<R: ImportResolverFacade>(
    facts: &mut HashMap<PathBuf, FileFacts>,
    queue_defs: &HashMap<PathBuf, HashMap<String, String>>,
    definitions: &HashMap<String, PathBuf>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
) -> Vec<InternalProducer> {
    let mut out = Vec::new();
    let mut opaque = Vec::new();
    let mut checks = Vec::new();
    for (path, file) in facts.iter() {
        if file.producers.is_empty()
            && file.job_id_sites.is_empty()
            && file.opaque_priority_bindings.is_empty()
        {
            continue;
        }
        let local = local_queues(path, file, queue_defs, definitions, resolver, remapper);
        let sites = super::producer_library::sites(facts, resolver, remapper, path, file);
        for (site, library, binding) in sites {
            let queue = resolved_binding(
                &local,
                facts,
                resolver,
                remapper,
                path,
                binding,
                definitions,
            );
            if queue.is_none()
                && crate::ordinary_export::matches(facts, resolver, remapper, path, &site.binding)
            {
                continue;
            }
            out.push(InternalProducer {
                site: site.clone(),
                queue,
                library,
            });
        }
        for (binding, check) in &file.job_id_sites {
            let target_path = match binding {
                JobIdQueue::Named(binding) => resolved_binding(
                    &local,
                    facts,
                    resolver,
                    remapper,
                    path,
                    binding,
                    definitions,
                )
                .is_some(),
                JobIdQueue::Namespace { source, exported } => lookup_export(
                    facts,
                    resolver,
                    remapper,
                    path,
                    source,
                    exported,
                    Want::Queue,
                )
                .is_some_and(|name| definitions.contains_key(&name)),
            };
            if target_path {
                checks.push((path.clone(), check.clone()));
            }
        }
        let queues = file
            .opaque_priority_bindings
            .iter()
            .filter_map(|binding| {
                resolved_binding(
                    &local,
                    facts,
                    resolver,
                    remapper,
                    path,
                    binding,
                    definitions,
                )
            })
            .map(|queue| (queue.queue_file, queue.queue_name))
            .collect::<Vec<_>>();
        if !queues.is_empty() {
            opaque.push((path.clone(), queues));
        }
    }
    for (path, queues) in opaque {
        if let Some(file) = facts.get_mut(&path) {
            file.opaque_priority_queues = queues;
        }
    }
    for (path, check) in checks {
        if let Some(file) = facts.get_mut(&path) {
            file.checks.push(check);
        }
    }
    out
}

pub(crate) fn resolved_binding<R: ImportResolverFacade>(
    local: &HashMap<String, QueueKey>,
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    binding: &ProducerBinding,
    definitions: &HashMap<String, PathBuf>,
) -> Option<QueueKey> {
    let binding = match binding {
        ProducerBinding::Unknown => return None,
        ProducerBinding::Named(binding) => binding,
        ProducerBinding::QueueName(name) => {
            return Some(QueueKey {
                queue_file: definitions.get(name)?.clone(),
                queue_name: name.clone(),
            });
        }
        ProducerBinding::Flow(queue_name) => {
            return Some(QueueKey {
                queue_file: definitions
                    .get(queue_name)
                    .cloned()
                    .unwrap_or_else(|| path.to_path_buf()),
                queue_name: queue_name.clone(),
            });
        }
        ProducerBinding::Local(declaration) => {
            match facts[path].queue_declarations.get(declaration)? {
                LocalQueue::Known(queue_name) => {
                    return Some(QueueKey {
                        queue_file: definitions
                            .get(queue_name)
                            .cloned()
                            .unwrap_or_else(|| path.to_path_buf()),
                        queue_name: queue_name.clone(),
                    });
                }
                LocalQueue::ImportedQueue(binding) => binding,
                LocalQueue::ImportedName(_) => return None,
            }
        }
    };
    local.get(binding).cloned().or_else(|| {
        crate::factory_resolve::binding_queue(facts, resolver, remapper, path, binding, definitions)
    })
}

pub(crate) fn local_queues<R: ImportResolverFacade>(
    path: &Path,
    facts: &FileFacts,
    queue_defs: &HashMap<PathBuf, HashMap<String, String>>,
    definitions: &HashMap<String, PathBuf>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
) -> HashMap<String, QueueKey> {
    let mut map = facts
        .queue_bindings
        .iter()
        .map(|(binding, queue_name)| {
            (
                binding.clone(),
                QueueKey {
                    queue_file: definitions
                        .get(queue_name)
                        .cloned()
                        .unwrap_or_else(|| path.to_path_buf()),
                    queue_name: queue_name.clone(),
                },
            )
        })
        .collect::<HashMap<_, _>>();
    for import in &facts.imports {
        let Some(target_path) = resolver.resolve(&import.source, path) else {
            continue;
        };
        let Some(target_path) = remapper.remap(&target_path) else {
            continue;
        };
        // `target_path` is a remapped fact path, and `queue_defs` is built from those keys.
        let exports = &queue_defs[&target_path];
        if let Some(queue_name) = exports.get(&import.imported) {
            map.insert(
                import.local.clone(),
                QueueKey {
                    queue_file: definitions.get(queue_name).cloned().unwrap_or(target_path),
                    queue_name: queue_name.clone(),
                },
            );
        }
    }
    map
}
