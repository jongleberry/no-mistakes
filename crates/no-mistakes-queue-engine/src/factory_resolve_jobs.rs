use super::{follow, FileFacts};
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;

/// Resolve job-name constants that processor extraction recorded by their local import names.
pub(super) fn resolve_imported_job_names<R: ImportResolverFacade>(
    facts: &mut HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
) {
    let mut resolved_by_file = Vec::new();
    for (path, file) in facts.iter() {
        let locals: BTreeSet<String> = file
            .referenced_job_imports
            .iter()
            .chain(
                file.dispatch
                    .values()
                    .flat_map(|dispatch| &dispatch.imports),
            )
            .chain(&file.dedup_job_imports)
            .cloned()
            .chain(
                file.workers
                    .iter()
                    .flat_map(|worker| worker.job_imports.iter().cloned()),
            )
            .chain(
                file.workers
                    .iter()
                    .flat_map(|worker| worker.subject_imports.iter().cloned()),
            )
            .collect();
        if locals.is_empty() && file.case_members.is_empty() {
            continue;
        }
        let resolved_jobs = locals
            .into_iter()
            .map(|local| {
                // Local aliases can overwrite string_imports by spelling.
                // Dispatch references were proven to bind to actual imports.
                let job = file
                    .imports
                    .iter()
                    .find(|import| import.local == local)
                    .and_then(|import| {
                        follow::lookup_export(
                            facts,
                            resolver,
                            remapper,
                            path,
                            &import.source,
                            &import.imported,
                            follow::Want::JobName,
                        )
                    });
                (local, job)
            })
            .collect();
        // Only properties already proven stable by the configured enqueue selectors
        // can supply an imported object label.
        let members = file
            .case_members
            .keys()
            .map(|pair| {
                let value = follow::lookup(
                    facts,
                    resolver,
                    remapper,
                    path,
                    &pair.0,
                    follow::Want::Property(&pair.1),
                );
                (pair.clone(), value)
            })
            .collect();
        resolved_by_file.push((path.clone(), resolved_jobs, members));
    }
    for (path, resolved_jobs, members) in resolved_by_file {
        if let Some(file) = facts.get_mut(&path) {
            resolve_file_jobs(file, &resolved_jobs);
            file.resolved_job_imports = resolved_jobs;
            file.case_members = members;
        }
    }
}

fn resolve_file_jobs(file: &mut FileFacts, resolved: &HashMap<String, Option<String>>) {
    for dispatch in file.dispatch.values_mut() {
        for local in &dispatch.imports {
            match resolved.get(local).and_then(Option::as_ref) {
                Some(job) => dispatch.jobs.push(job.clone()),
                None => dispatch.uncertain = true,
            }
        }
    }
    for worker in &mut file.workers {
        if worker.job_imports.is_empty() {
            continue;
        }
        let mut unresolved = false;
        for local in &worker.job_imports {
            match resolved.get(local).and_then(Option::as_ref) {
                Some(job) => worker.jobs.push(job.clone()),
                None => unresolved = true,
            }
        }
        worker.jobs.sort();
        worker.jobs.dedup();
        worker.dispatch_uncertain |= unresolved;
        worker.wildcard = worker.dynamic_dispatch || unresolved;
    }
    for worker in &mut file.workers {
        if worker.subject_imports.is_empty() {
            continue;
        }
        let mut unresolved = false;
        for local in &worker.subject_imports {
            match resolved.get(local).and_then(Option::as_ref) {
                Some(subject) => worker.subjects.push(subject.clone()),
                None => unresolved = true,
            }
        }
        worker.subjects.sort();
        worker.subjects.dedup();
        worker.subjects_unreadable |= unresolved;
    }
    if file.referenced_job_imports.is_empty() {
        return;
    }
    let mut unresolved = false;
    let mut imported_jobs = Vec::new();
    for local in &file.referenced_job_imports {
        match resolved.get(local).and_then(Option::as_ref) {
            Some(job) => imported_jobs.push(job.clone()),
            None => unresolved = true,
        }
    }
    file.referenced_jobs.extend(imported_jobs);
    file.referenced_jobs.sort();
    file.referenced_jobs.dedup();
    file.referenced_jobs_dynamic |= unresolved;
}
