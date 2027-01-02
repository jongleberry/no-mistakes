//! `this.repo = repo` with an imported `repo` may hold anything. Only an import
//! that resolves to a queue makes its untyped field a queue.
use super::{local_queues, resolved_binding};
use crate::extract::FileFacts;
use crate::extract_model::{HeldNote, JobIdQueue, LocalQueue, ProducerBinding};
use crate::factory_resolve::names_a_queue;
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

pub(crate) fn drop_unresolved_field_imports<R: ImportResolverFacade>(
    facts: &mut HashMap<PathBuf, FileFacts>,
    queue_defs: &HashMap<PathBuf, HashMap<String, String>>,
    definitions: &HashMap<String, PathBuf>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
) {
    let mut drops = HashMap::new();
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
                    // A queue that no file declares stays, to be reported as unresolved.
                    && !matches!(
                        file.queue_declarations.get(&field),
                        Some(LocalQueue::ImportedQueue(binding))
                            if names_a_queue(facts, resolver, remapper, path, binding)
                    )
            })
            .collect::<HashSet<_>>();
        if !unresolved.is_empty() {
            drops.insert(path.clone(), unresolved);
        }
    }
    for (path, file) in facts.iter_mut() {
        let dropped = drops.get(path);
        if !file.class_fields.held.is_empty() {
            restore_held(file, dropped);
        }
        if let Some(fields) = dropped {
            drop_fields(file, fields);
        }
    }
}

/// Reports what was held for every field that stays a queue.
fn restore_held(file: &mut FileFacts, dropped: Option<&HashSet<u32>>) {
    for (field, note) in std::mem::take(&mut file.class_fields.held) {
        if dropped.is_some_and(|fields| fields.contains(&field)) {
            continue;
        }
        match note {
            HeldNote::Check(check) => file.checks.push(check),
            HeldNote::DebounceAbstention(line) => file.debounce_ttl_abstentions.push(line),
        }
    }
}

fn drop_fields(file: &mut FileFacts, fields: &HashSet<u32>) {
    let dropped = |binding: &ProducerBinding| matches!(binding, ProducerBinding::Local(at) if fields.contains(at));
    // A publish still goes through the publisher evidence check. A missing
    // field import can conceal a Broadcast even without a known queue.
    file.producers
        .retain(|producer| producer.broadcast_publish || !dropped(&producer.binding));
    file.job_option_sites
        .retain(|site| !site.binding.as_ref().is_some_and(dropped));
    file.job_state_sites.retain(|site| !dropped(&site.binding));
    file.opaque_priority_bindings
        .retain(|binding| !dropped(binding));
    file.job_id_sites
        .retain(|(queue, _)| !matches!(queue, JobIdQueue::Named(binding) if dropped(binding)));
}
