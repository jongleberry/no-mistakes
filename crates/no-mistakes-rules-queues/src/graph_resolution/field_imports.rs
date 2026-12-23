//! `this.repo = repo` with an imported `repo` may hold anything. Only an import
//! that resolves to a queue makes its untyped field a queue.
use super::{local_queues, resolved_binding};
use crate::extract::FileFacts;
use crate::extract_model::{JobIdQueue, ProducerBinding};
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub(crate) fn drop_unresolved_field_imports<R: ImportResolverFacade>(
    facts: &mut HashMap<PathBuf, FileFacts>,
    queue_defs: &HashMap<PathBuf, HashMap<String, String>>,
    definitions: &HashMap<String, PathBuf>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
) {
    let mut drops = Vec::new();
    for (path, file) in facts.iter() {
        if file.class_fields.imported.is_empty() {
            continue;
        }
        let local = local_queues(path, file, queue_defs, definitions, resolver, remapper);
        let unresolved = file
            .class_fields
            .imported
            .iter()
            .copied()
            .filter(|&field| {
                resolved_binding(
                    &local,
                    facts,
                    resolver,
                    remapper,
                    path,
                    &ProducerBinding::Local(field),
                    definitions,
                )
                .is_none()
            })
            .collect::<HashSet<_>>();
        if !unresolved.is_empty() {
            drops.push((path.clone(), unresolved));
        }
    }
    for (path, fields) in drops {
        if let Some(file) = facts.get_mut(&path) {
            drop_fields(file, &fields);
        }
    }
}

fn drop_fields(file: &mut FileFacts, fields: &HashSet<u32>) {
    let dropped = |binding: &ProducerBinding| matches!(binding, ProducerBinding::Local(at) if fields.contains(at));
    file.producers
        .retain(|producer| !dropped(&producer.binding));
    file.job_option_sites
        .retain(|site| !site.binding.as_ref().is_some_and(dropped));
    file.job_state_sites.retain(|site| !dropped(&site.binding));
    file.opaque_priority_bindings
        .retain(|binding| !dropped(binding));
    file.job_id_sites
        .retain(|(queue, _)| !matches!(queue, JobIdQueue::Named(binding) if dropped(binding)));
}
