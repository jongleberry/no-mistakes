use crate::extract::{FileFacts, WorkerSite};
use crate::facts::ProcessorModule;
use crate::graph_model::ProcessorTargets;
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use std::collections::HashMap;
use std::path::PathBuf;

/// Keep one worker registration, with a separate edge destination for
/// each processor that handles a job.
pub(super) fn resolve<R: ImportResolverFacade>(
    site: &mut WorkerSite,
    alternatives: Option<&[ProcessorModule]>,
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
) -> ProcessorTargets {
    let importer = &site.file;
    let resolve_file = |module: &ProcessorModule| {
        resolver
            .resolve(&module.source, importer)
            .and_then(|path| remapper.remap(&path))
    };
    let mut result = ProcessorTargets::default();
    let targets = &mut result.literal;
    let Some(modules) = alternatives else {
        site.processor_file = site.processor_specifier.as_ref().and_then(resolve_file);
        adopt_processor_jobs(site, facts);
        return result;
    };
    for job in &site.jobs {
        targets
            .entry(job.clone())
            .or_default()
            .push(site.file.clone());
    }
    for module in modules {
        let Some(file) = resolve_file(module) else {
            site.dispatch_uncertain = true;
            continue;
        };
        let processor = &facts[&file];
        if processor.has_default_function && !module.selects_default(processor) {
            site.dispatch_uncertain = true;
            continue;
        }
        site.dispatch_read = true;
        let uncertain = module.uncertain_dispatch(processor);
        site.dispatch_uncertain |= uncertain;
        if processor.referenced_jobs.is_empty() || processor.processes_other_names {
            site.wildcard = true;
            if module.selects_default(processor) && processor.tracked_default_job && !uncertain {
                result.all.push(file.clone());
            } else {
                site.dispatch_uncertain = true;
            }
        }
        for job in &processor.referenced_jobs {
            targets.entry(job.clone()).or_default().push(file.clone());
        }
    }
    site.wildcard |= site.dispatch_uncertain;
    site.jobs = targets.keys().cloned().collect();
    site.jobs.sort();
    for files in targets.values_mut() {
        files.sort();
        files.dedup();
    }
    result.all.sort();
    result.all.dedup();
    result
}

fn adopt_processor_jobs(site: &mut WorkerSite, facts: &HashMap<PathBuf, FileFacts>) {
    if !site.jobs.is_empty() {
        return;
    }
    let Some(file) = &site.processor_file else {
        return;
    };
    // `processor_file` is remapped from `facts.keys()`.
    let processor = &facts[file];
    let Some(module) = &site.processor_specifier else {
        return;
    };
    if processor.has_default_function && !module.selects_default(processor) {
        return;
    }
    site.dispatch_uncertain = module.uncertain_dispatch(processor);
    let jobs = processor.referenced_jobs.clone();
    if jobs.is_empty() {
        return;
    }
    site.jobs = jobs;
    // Unknown dispatch prevents unmatched-producer findings without
    // inventing worker edges for jobs outside the literal set.
    site.wildcard = site.dispatch_uncertain || site.accepts_all_jobs(processor);
}
