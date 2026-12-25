//! The names that the queue code of one file takes from other files.
use crate::queue::extract::FileFacts;
use crate::queue::extract_model::wrapper::{Name, Queue};
use crate::queue::extract_model::{LocalQueue, ProducerBinding, BOUND_DEFAULT};
use std::collections::BTreeSet;

/// Local names used as a queue, a queue name, a job name or a single-flight
/// function. An ordering key, a `case` label and the job name of an enqueue
/// factory do not count: the policies judge them alike when their file parses.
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
        )
        .chain(
            file.enqueue_wrappers
                .iter()
                .filter_map(|site| match &site.target.queue {
                    Queue::Binding(binding) => Some(binding),
                    Queue::Name(_) | Queue::Unknown => None,
                }),
        )
        .collect::<Vec<_>>();
    names.extend(bindings.iter().copied().filter_map(binding_name));
    // `this.db = db` holds an import too. It is a queue only if it is used as one.
    let unused_field = |id: &u32| {
        file.class_fields.imported.contains(id)
            && !bindings
                .iter()
                .any(|binding| matches!(binding, ProducerBinding::Local(at) if at == id))
    };
    names.extend(
        file.queue_declarations
            .iter()
            .filter(|(id, _)| !unused_field(id))
            .filter_map(|(_, queue)| match queue {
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
                Queue::Name(Name::Literal(_)) | Queue::Binding(_) | Queue::Unknown => None,
            }),
    );
    // Only `singleFlight` reads job names, and only of enqueues with a known key.
    names.extend(
        file.producers
            .iter()
            .filter(|site| site.ordering_key.is_some())
            .filter_map(|site| site.job_import.as_deref()),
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

/// The specifier and the exported name that the local name stands for.
pub(super) fn import_source(file: &FileFacts, name: &str) -> Option<(String, String)> {
    named_import(file, name).or_else(|| {
        let (object, member) = name.split_once('.')?;
        named_import(file, object).or_else(|| {
            let specifier = file.namespace_imports.get(object)?;
            Some((specifier.clone(), member.to_string()))
        })
    })
}

fn named_import(file: &FileFacts, name: &str) -> Option<(String, String)> {
    file.string_imports.get(name).cloned().or_else(|| {
        file.imports
            .iter()
            .find(|import| import.local == name)
            .map(|import| (import.source.clone(), import.imported.clone()))
    })
}

/// The local name that a default import stands for, or the export name itself.
fn local_name<'a>(file: &'a FileFacts, name: &'a str) -> &'a str {
    if matches!(name, BOUND_DEFAULT | "default") {
        file.default_export_alias.as_deref().unwrap_or("default")
    } else {
        name
    }
}

pub(super) fn exports_a_default_queue(file: &FileFacts) -> bool {
    [BOUND_DEFAULT, "default", local_name(file, "default")]
        .iter()
        .any(|&name| file.queue_exports.contains_key(name))
}

pub(super) fn declares(file: &FileFacts, name: &str) -> bool {
    let local = local_name(file, name);
    file.queue_exports.contains_key(name)
        || file.queue_exports.contains_key(local)
        || file.exported_strings.contains_key(local)
        || file.stable_exported_strings.contains_key(local)
        || file.exported_values.contains(local) && forwarded_locals(file, local).is_empty()
}

/// Where a barrel takes an export from.
pub(super) fn forwarded(file: &FileFacts, name: &str) -> Vec<(String, String)> {
    let default = matches!(name, BOUND_DEFAULT | "default");
    let name = local_name(file, name);
    if default && name != "default" {
        // `export default <name>` of an import, or of a constant that holds one.
        return match import_source(file, name) {
            Some(source) => vec![source],
            None => forwarded_locals(file, name),
        };
    }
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
        .filter_map(|local| import_source(file, local))
        .collect()
}
