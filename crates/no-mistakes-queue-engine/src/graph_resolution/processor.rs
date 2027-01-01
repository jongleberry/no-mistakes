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
        if let (Some(file), Some(export)) = (
            &site.processor_file,
            site.processor_specifier
                .as_ref()
                .and_then(|module| module.export.as_deref()),
        ) {
            site.dispatch_read = true;
            let Some((path, dispatch)) = selected(file, export, facts, resolver, remapper) else {
                site.dispatch_uncertain = true;
                site.wildcard = true;
                return result;
            };
            site.processor_file = Some(path.clone());
            site.dispatch_uncertain |= dispatch.uncertain;
            site.jobs.clone_from(&dispatch.jobs);
            site.jobs.sort();
            site.jobs.dedup();
            site.wildcard = site.dispatch_uncertain || dispatch.fallback || site.jobs.is_empty();
            if site.wildcard && !site.dispatch_uncertain {
                result.all.push(path);
            }
        } else {
            adopt_processor_jobs(site, facts);
        }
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
        let Some((file, dispatch)) = module
            .export
            .as_deref()
            .and_then(|name| selected(&file, name, facts, resolver, remapper))
        else {
            site.dispatch_uncertain = true;
            continue;
        };
        site.dispatch_read = true;
        site.dispatch_uncertain |= dispatch.uncertain;
        if dispatch.uncertain {
            result.uncertain.push(file.clone());
        } else if dispatch.jobs.is_empty() || dispatch.fallback {
            site.wildcard = true;
            result.all.push(file.clone());
        }
        for job in &dispatch.jobs {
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
    site.dispatch_uncertain |= module.uncertain_dispatch(processor);
    let jobs = processor.referenced_jobs.clone();
    if jobs.is_empty() {
        return;
    }
    site.jobs = jobs;
    // Unknown dispatch prevents unmatched-producer findings without
    // inventing worker edges for jobs outside the literal set.
    site.wildcard = site.dispatch_uncertain || site.accepts_all_jobs(processor);
}

fn selected<'a, R: ImportResolverFacade>(
    file: &std::path::Path,
    export: &str,
    facts: &'a HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
) -> Option<(PathBuf, &'a crate::extract_processor::exports::Dispatch)> {
    use crate::extract_processor::exports::CommonJs;
    use crate::{follow_export, ExportEnd, FollowKind};
    if export == "default" {
        let processor = facts.get(file)?;
        match &processor.commonjs {
            CommonJs::Absent => {}
            CommonJs::Unknown => return None,
            CommonJs::Binding(name) => {
                return Some((file.to_owned(), processor.dispatch.get(name)?));
            }
        }
    }
    let followed = follow_export(facts, resolver, remapper, file, export, FollowKind::Value);
    let ExportEnd::Origin(origin) = followed.end? else {
        return None;
    };
    let processor = facts.get(&origin.file)?;
    let binding = if origin.binding == "default" {
        processor
            .default_function_name
            .as_deref()
            .unwrap_or("default")
    } else {
        &origin.binding
    };
    let dispatch = processor.dispatch.get(binding).or_else(|| {
        (processor.default_function_name.as_deref() == Some(binding))
            .then(|| processor.dispatch.get("default"))
            .flatten()
    })?;
    Some((origin.file, dispatch))
}
