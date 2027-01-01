use crate::extract::FileFacts;
use crate::graph_model::InternalWorker;
use crate::types::QueueKey;
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

mod factory_defaults;
mod field_imports;
mod job_option_sites;
mod member_flow;
pub(super) mod members;
mod processor;
mod producer_library;
pub(crate) use producer_library::binding_queue_library;
mod queue_origin;
mod value_exports;

pub(super) use factory_defaults::resolve_factory_defaults;
pub(super) use field_imports::drop_unresolved_field_imports;
pub(super) use job_option_sites::resolve_job_option_sites;
pub(crate) use queue_origin::may_be_queue;

pub(super) fn queue_definitions(
    facts: &HashMap<PathBuf, FileFacts>,
) -> HashMap<PathBuf, HashMap<String, String>> {
    facts
        .iter()
        .map(|(path, facts)| (path.clone(), facts.queue_exports.clone()))
        .collect()
}

#[path = "graph_resolution_producers.rs"]
mod producers;

pub(super) use producers::resolve_producers;
pub(crate) use producers::{local_queues, resolved_binding};

pub(super) fn resolve_workers<R: ImportResolverFacade>(
    root: &Path,
    facts: &HashMap<PathBuf, FileFacts>,
    definitions: &HashMap<String, PathBuf>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
) -> Vec<InternalWorker> {
    let mut out = Vec::new();
    let mut reachable_by_file: HashMap<PathBuf, HashSet<PathBuf>> = HashMap::new();
    for (path, file) in facts {
        for (index, site) in file.workers.iter().enumerate() {
            let queue = site.queue_name.as_ref().and_then(|name| {
                definitions.get(name).map(|file| QueueKey {
                    queue_file: file.clone(),
                    queue_name: name.clone(),
                })
            });
            // Imported case labels have now resolved. An unknown label can
            // still divert jobs away from an otherwise reachable fallback.
            let fallback = site.dynamic_dispatch && !site.dispatch_uncertain;
            let mut site = site.clone();
            let mut alternative_targets = processor::resolve(
                &mut site,
                file.processor_alternatives.get(&index).map(Vec::as_slice),
                facts,
                resolver,
                remapper,
            );
            if fallback || file.local_all_jobs.contains(&index) {
                alternative_targets.all.push(path.clone());
            }
            resolve_sweep_modules(root, path, &mut site, facts, resolver, remapper);
            let reachable_files =
                if queue.is_none() && site.queue_name.is_none() && site.queue_name_import.is_none()
                {
                    reachable_by_file
                        .entry(path.clone())
                        .or_insert_with(|| reachable_worker_files(path, facts, resolver, remapper))
                        .clone()
                } else {
                    HashSet::new()
                };
            out.push(InternalWorker {
                check: Default::default(),
                site,
                queue,
                alternative_targets,
                reachable_files,
            });
        }
    }
    out
}

fn resolve_sweep_modules<R: ImportResolverFacade>(
    root: &Path,
    importer: &Path,
    site: &mut crate::extract::WorkerSite,
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
) {
    for sweep in &mut site.sweep_calls {
        if let Some(resolved) = resolver
            .resolve(&sweep.module, importer)
            .and_then(|path| remapper.remap(&path))
        {
            match value_exports::resolve_value_origin(
                facts,
                resolver,
                remapper,
                &resolved,
                &sweep.export,
            ) {
                value_exports::ValueOriginResolution::Resolved(origin) => {
                    sweep.identity = format!("file:{}", origin.file.display());
                    sweep.module = crate::source::relative_string(root, &origin.file);
                    sweep.export = origin.export;
                    sweep.origin_unresolved = false;
                    sweep.unresolved_exports.clear();
                }
                value_exports::ValueOriginResolution::Unresolved { seen_exports } => {
                    let barrel = crate::source::relative_string(root, &resolved);
                    sweep.identity = format!("unresolved-origin:{barrel}:{}", sweep.export);
                    sweep.module = barrel;
                    sweep.origin_unresolved = true;
                    sweep.unresolved_exports = seen_exports;
                }
            }
        } else if importer_scoped(&sweep.module) {
            sweep.identity = format!(
                "unresolved:{}:{}",
                crate::source::relative_string(root, importer),
                sweep.module
            );
        } else {
            sweep.identity = format!("package:{}", sweep.module);
        }
    }
}

fn importer_scoped(specifier: &str) -> bool {
    specifier == "."
        || specifier == ".."
        || specifier.starts_with("./")
        || specifier.starts_with("../")
        || Path::new(specifier).is_absolute()
}

fn reachable_worker_files<R: ImportResolverFacade>(
    start: &Path,
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
) -> HashSet<PathBuf> {
    let mut visited = HashSet::from([start.to_path_buf()]);
    let mut stack = vec![start.to_path_buf()];
    while let Some(current) = stack.pop() {
        let file = &facts[&current];
        let sources = file
            .imports
            .iter()
            .map(|imp| imp.source.as_str())
            .chain(file.namespace_imports.values().map(String::as_str))
            .chain(file.export_from.values().map(|(source, _)| source.as_str()))
            .chain(file.star_exports.iter().map(String::as_str));
        for specifier in sources {
            if let Some(target) = resolver
                .resolve(specifier, &current)
                .and_then(|resolved| remapper.remap(&resolved))
            {
                if visited.insert(target.clone()) {
                    stack.push(target);
                }
            }
        }
    }
    visited
}
