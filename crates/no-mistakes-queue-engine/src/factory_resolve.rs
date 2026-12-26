use crate::extract::FileFacts;
use crate::extract_model::{LocalQueue, ProducerBinding};
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub(super) fn resolve_imported_queue_names<R: ImportResolverFacade>(
    facts: &mut HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
) {
    for _ in 0..facts.len().saturating_add(1) {
        let updates = pending_updates(facts, resolver, remapper);
        if updates.is_empty() {
            break;
        }
        for update in updates {
            apply_update(facts, update);
        }
    }
    declarations::resolve_names(facts, resolver, remapper);
    super::enqueue_wrapper::resolve(facts, resolver, remapper);
}

enum Update {
    Binding {
        file: PathBuf,
        binding: String,
        queue_name: String,
    },
    Export {
        file: PathBuf,
        exported: String,
        queue_name: String,
    },
    Worker {
        file: PathBuf,
        index: usize,
        queue_name: String,
    },
    ProducerJob {
        file: PathBuf,
        index: usize,
        job: String,
    },
}

fn pending_updates<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
) -> Vec<Update> {
    let mut updates = Vec::new();
    for (path, file) in facts {
        for (binding, local) in &file.pending_queue_bindings {
            if file.queue_bindings.contains_key(binding) {
                continue;
            }
            if let Some(queue_name) =
                follow::lookup(facts, resolver, remapper, path, local, follow::Want::Either)
            {
                updates.push(Update::Binding {
                    file: path.clone(),
                    binding: binding.clone(),
                    queue_name,
                });
            }
        }
        for (exported, local) in &file.reexports {
            if file.queue_exports.contains_key(exported) {
                continue;
            }
            let queue_name =
                follow::reexport_queue(facts, resolver, remapper, path, file, exported, local);
            if let Some(queue_name) = queue_name {
                updates.push(Update::Export {
                    file: path.clone(),
                    exported: exported.clone(),
                    queue_name,
                });
            }
        }
        for (index, worker) in file.workers.iter().enumerate() {
            let (None, Some(local)) = (&worker.queue_name, &worker.queue_name_import) else {
                continue;
            };
            if let Some(queue_name) =
                follow::lookup(facts, resolver, remapper, path, local, follow::Want::Either)
            {
                updates.push(Update::Worker {
                    file: path.clone(),
                    index,
                    queue_name,
                });
            }
        }
    }
    updates.extend(declarations::star_and_job_updates(
        facts, resolver, remapper,
    ));
    updates
}

fn apply_update(facts: &mut HashMap<PathBuf, FileFacts>, update: Update) -> bool {
    match update {
        Update::Binding {
            file,
            binding,
            queue_name,
        } => {
            let Some(file) = facts.get_mut(&file) else {
                return false;
            };
            let inserted = file
                .queue_bindings
                .insert(binding.clone(), queue_name.clone())
                .is_none();
            if file.exported_values.contains(&binding) {
                file.queue_exports.insert(binding, queue_name);
            }
            inserted
        }
        Update::Export {
            file,
            exported,
            queue_name,
        } => {
            let Some(file) = facts.get_mut(&file) else {
                return false;
            };
            file.queue_exports.insert(exported, queue_name).is_none()
        }
        Update::Worker {
            file,
            index,
            queue_name,
        } => {
            let Some(worker) = facts
                .get_mut(&file)
                .and_then(|file| file.workers.get_mut(index))
            else {
                return false;
            };
            if worker.queue_name.is_some() {
                return false;
            }
            worker.queue_name = Some(queue_name);
            true
        }
        Update::ProducerJob { file, index, job } => {
            let Some(producer) = facts
                .get_mut(&file)
                .and_then(|file| file.producers.get_mut(index))
            else {
                return false;
            };
            if producer.job.is_some() {
                return false;
            }
            producer.job = Some(job);
            true
        }
    }
}

#[path = "factory_resolve_follow.rs"]
pub(super) mod follow;
#[cfg(test)]
#[path = "factory_resolve_tests.rs"]
mod tests;

pub(super) fn binding_queue<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    binding: &str,
    definitions: &HashMap<String, PathBuf>,
) -> Option<crate::types::QueueKey> {
    let queue_name = follow::lookup(
        facts,
        resolver,
        remapper,
        path,
        binding,
        follow::Want::Queue,
    )?;
    Some(crate::types::QueueKey {
        queue_file: definitions.get(&queue_name)?.clone(),
        queue_name,
    })
}

#[path = "factory_resolve_declarations.rs"]
mod declarations;

pub(super) use declarations::{declaring_files, definition_files, field_only_queue_names};
pub(super) use follow::{lookup_queue_origin, names_a_queue};
