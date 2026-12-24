//! The names that the queue code of one file takes from other files.
use crate::queue::extract::FileFacts;
use crate::queue::extract_model::wrapper::{Name, Queue};
use crate::queue::extract_model::{LocalQueue, ProducerBinding};
use std::collections::BTreeSet;

/// Local names used as a queue, a queue name or a single-flight function.
pub(super) fn queue_references(file: &FileFacts) -> BTreeSet<&str> {
    let mut names = BTreeSet::new();
    let bindings = file
        .producers
        .iter()
        .map(|site| &site.binding)
        .chain(
            file.job_option_sites
                .iter()
                .filter_map(|site| site.binding.as_ref()),
        )
        .chain(
            file.job_state_sites
                .iter()
                .flat_map(|site| [Some(&site.binding), site.action_binding.as_ref()])
                .flatten(),
        );
    names.extend(bindings.filter_map(binding_name));
    names.extend(
        file.queue_declarations
            .values()
            .filter_map(|queue| match queue {
                LocalQueue::ImportedName(name) | LocalQueue::ImportedQueue(name) => {
                    Some(name.as_str())
                }
                LocalQueue::Known(_) => None,
            }),
    );
    names.extend(file.pending_queue_bindings.values().map(String::as_str));
    names.extend(
        file.workers
            .iter()
            .filter_map(|worker| worker.queue_name_import.as_deref()),
    );
    names.extend(
        file.enqueue_wrappers
            .iter()
            .filter_map(|site| match &site.target.queue {
                Queue::Name(Name::Import { local, .. }) => Some(local.as_str()),
                Queue::Binding(binding) => binding_name(binding),
                Queue::Name(Name::Literal(_)) | Queue::Unknown => None,
            }),
    );
    let configured = file
        .workers
        .iter()
        .flat_map(|worker| &worker.sweep_calls)
        .filter(|sweep| sweep.configured || sweep.matches_configured_name);
    names.extend(configured.flat_map(|sweep| {
        file.imports
            .iter()
            .filter(|import| import.imported == sweep.export)
            .map(|import| import.local.as_str())
    }));
    names
}

fn binding_name(binding: &ProducerBinding) -> Option<&str> {
    match binding {
        ProducerBinding::Named(name) => Some(name),
        ProducerBinding::Local(_)
        | ProducerBinding::Flow(_)
        | ProducerBinding::QueueName(_)
        | ProducerBinding::Unknown => None,
    }
}

/// `(specifier, exported name)` pairs that can hold the local name.
pub(super) fn import_sources(file: &FileFacts, name: &str) -> Vec<(String, String)> {
    if let Some(import) = named_import(file, name) {
        return vec![import];
    }
    let Some((object, member)) = name.split_once('.') else {
        return Vec::new();
    };
    if let Some(import) = named_import(file, object) {
        return vec![import];
    }
    file.namespace_import_sources
        .iter()
        .map(|specifier| (specifier.clone(), member.to_string()))
        .collect()
}

fn named_import(file: &FileFacts, name: &str) -> Option<(String, String)> {
    file.string_imports.get(name).cloned().or_else(|| {
        file.imports
            .iter()
            .find(|import| import.local == name)
            .map(|import| (import.source.clone(), import.imported.clone()))
    })
}

pub(super) fn declares(file: &FileFacts, name: &str) -> bool {
    file.queue_exports.contains_key(name)
        || file.exported_strings.contains_key(name)
        || file.stable_exported_strings.contains_key(name)
        || file.exported_values.contains(name) && forwarded_locals(file, name).is_empty()
}

/// Where a barrel takes an export from.
pub(super) fn forwarded(file: &FileFacts, name: &str) -> Vec<(String, String)> {
    if let Some(source) = file.export_from.get(name) {
        return vec![source.clone()];
    }
    let locals = forwarded_locals(file, name);
    if !locals.is_empty() {
        return locals;
    }
    file.star_exports
        .iter()
        .map(|specifier| (specifier.clone(), name.to_string()))
        .collect()
}

/// `import { a } from "./a"; export { a }` and `export const b = a`.
fn forwarded_locals(file: &FileFacts, name: &str) -> Vec<(String, String)> {
    file.reexports
        .iter()
        .filter(|(exported, _)| exported == name)
        .map(|(_, local)| local)
        .chain(file.exported_initializers.get(name))
        .flat_map(|local| import_sources(file, local))
        .collect()
}
