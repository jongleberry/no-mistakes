use super::{defaults, FileFacts, Path, Update};

/// Carry namespace objects alongside ordinary queue exports in the same
/// fixed point. They can expose queues but are never queue bindings.
pub(super) fn collect<'a>(
    updates: &mut Vec<Update>,
    path: &Path,
    file: &FileFacts,
    target: impl Fn(&str) -> Option<&'a FileFacts>,
) {
    let sites = &file.forwarding;
    for (name, source) in &sites.namespace_exports {
        if !sites.queue_namespaces.contains(name)
            && target(source).is_some_and(|module| {
                !module.queue_exports.is_empty() || !module.forwarding.queue_namespaces.is_empty()
            })
        {
            publish(updates, path, name);
        }
    }
    for (name, (source, imported)) in &file.export_from {
        if !sites.queue_namespaces.contains(name)
            && target(source)
                .is_some_and(|module| module.forwarding.queue_namespaces.contains(imported))
        {
            publish(updates, path, name);
        }
    }
}

pub(super) fn star(updates: &mut Vec<Update>, path: &Path, file: &FileFacts, other: &FileFacts) {
    for name in &other.forwarding.queue_namespaces {
        if !file.forwarding.queue_namespaces.contains(name)
            && !file.forwarding.namespace_exports.contains_key(name)
            && defaults::export_star_copies(file, name)
        {
            publish(updates, path, name);
        }
    }
}

fn publish(updates: &mut Vec<Update>, path: &Path, name: &str) {
    updates.push(Update::Namespace {
        file: path.to_path_buf(),
        exported: name.to_owned(),
    });
}
