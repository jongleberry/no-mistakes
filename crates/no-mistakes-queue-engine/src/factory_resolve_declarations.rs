use super::{follow, FileFacts, ImportResolverFacade, LocalQueue, ProducerBinding, Update};
use crate::class_fields::FIELD_ID;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

pub(super) fn resolve_names<R: ImportResolverFacade>(
    facts: &mut HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
) {
    let mut updates = Vec::new();
    for (path, file) in facts.iter() {
        for (&declaration, queue) in &file.queue_declarations {
            if let LocalQueue::ImportedName(imported) = queue {
                if let Some(name) = follow::lookup(
                    facts,
                    resolver,
                    remapper,
                    path,
                    imported,
                    follow::Want::Either,
                ) {
                    updates.push((path.clone(), declaration, name));
                }
            }
        }
    }
    for (path, declaration, name) in updates {
        if let Some(file) = facts.get_mut(&path) {
            file.queue_declarations
                .insert(declaration, LocalQueue::Known(name));
        }
    }
}

/// Queue names that module bindings and variable declarations give a file.
fn variable_queue_names(file: &FileFacts) -> impl Iterator<Item = &str> {
    file.queue_bindings
        .values()
        .map(String::as_str)
        .chain(declared_queue_names(file, false))
}

fn declared_queue_names(file: &FileFacts, fields: bool) -> impl Iterator<Item = &str> {
    file.queue_declarations
        .iter()
        .filter_map(move |(declaration, queue)| match queue {
            LocalQueue::Known(name)
                if (declaration & FIELD_ID != 0) == fields
                    && !file.class_fields.members.reads.contains_key(declaration) =>
            {
                Some(name.as_str())
            }
            _ => None,
        })
}

/// The files that declare each queue name. A class field counts only for a name
/// that no variable declares, so it never makes such a name ambiguous.
pub(crate) fn declaring_files<'a>(
    files: impl Iterator<Item = (&'a PathBuf, &'a FileFacts)> + Clone,
) -> HashMap<&'a str, BTreeSet<&'a PathBuf>> {
    let mut out = HashMap::<&str, BTreeSet<&PathBuf>>::new();
    for (path, file) in files.clone() {
        for name in variable_queue_names(file) {
            out.entry(name).or_default().insert(path);
        }
    }
    let mut fields = HashMap::<&str, BTreeSet<&PathBuf>>::new();
    for (path, file) in files {
        for name in declared_queue_names(file, true) {
            fields.entry(name).or_default().insert(path);
        }
    }
    for (name, paths) in fields {
        out.entry(name).or_insert(paths);
    }
    out
}

pub(crate) fn definition_files(
    facts: &HashMap<PathBuf, FileFacts>,
    root: &Path,
    test_scope: &dyn crate::TestScopeMatcher,
) -> HashMap<String, PathBuf> {
    let mut paths = facts.keys().collect::<Vec<_>>();
    paths.sort();
    let (test_paths, prod_paths): (Vec<_>, Vec<_>) = paths
        .into_iter()
        .partition(|path| test_scope.is_match(root, path));
    let mut out = HashMap::new();
    let mut wrappers = std::collections::BTreeSet::new();
    // Module-level queue bindings in non-test files win canonical queue ownership
    // over function-local handles (such as prefixed test/local helpers) and test files.
    for group in [&prod_paths, &test_paths] {
        for path in group {
            for name in facts[*path].queue_bindings.values() {
                out.entry(name.clone()).or_insert_with(|| (*path).clone());
            }
        }
        for path in group {
            let file = &facts[*path];
            for name in variable_queue_names(file) {
                out.entry(name.to_string())
                    .or_insert_with(|| (*path).clone());
            }
            for producer in &file.producers {
                match &producer.binding {
                    ProducerBinding::Flow(name) => {
                        out.entry(name.clone()).or_insert_with(|| (*path).clone());
                    }
                    ProducerBinding::QueueName(name) => {
                        wrappers.insert(name.clone());
                    }
                    _ => {}
                }
            }
        }
    }
    // A class field names a queue file only when nothing else does.
    for path in prod_paths.iter().chain(&test_paths) {
        for name in declared_queue_names(&facts[*path], true) {
            out.entry(name.to_string())
                .or_insert_with(|| (*path).clone());
        }
    }
    for name in wrappers {
        out.entry(name.clone())
            .or_insert_with(|| PathBuf::from(format!("queue:{name}")));
    }
    out
}

#[path = "factory_resolve_field_only.rs"]
mod field_only;
pub(crate) use field_only::field_only_queue_names;

#[path = "factory_resolve_defaults.rs"]
mod defaults;
#[path = "factory_resolve/namespaces.rs"]
mod namespaces;

pub(super) fn star_and_job_updates<R: ImportResolverFacade>(
    facts: &std::collections::HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
) -> Vec<Update> {
    let mut updates = defaults::default_export_updates(facts, resolver, remapper);
    let namespaces = facts
        .values()
        .any(|f| !f.forwarding.namespace_calls.is_empty());
    for (path, file) in facts {
        let target = |source: &str| {
            resolver
                .resolve(source, path)
                .and_then(|p| remapper.remap(&p))
                .and_then(|p| facts.get(&p))
        };
        if namespaces {
            namespaces::collect(&mut updates, path, file, target);
        }
        for specifier in &file.star_exports {
            let Some(other) = target(specifier) else {
                continue;
            };
            namespaces::star(&mut updates, path, file, other);
            for (name, queue_name) in &other.queue_exports {
                if !defaults::export_star_copies(file, name) {
                    continue;
                }
                updates.push(Update::Export {
                    file: path.clone(),
                    exported: name.clone(),
                    queue_name: queue_name.clone(),
                });
            }
        }
        for (index, producer) in file.producers.iter().enumerate() {
            if producer.job.is_some() {
                continue;
            }
            let Some(local) = &producer.job_import else {
                continue;
            };
            let Some(job) = super::follow::lookup(
                facts,
                resolver,
                remapper,
                path,
                local,
                super::follow::Want::Either,
            ) else {
                continue;
            };
            updates.push(Update::ProducerJob {
                file: path.clone(),
                index,
                job,
            });
        }
    }
    updates
}
