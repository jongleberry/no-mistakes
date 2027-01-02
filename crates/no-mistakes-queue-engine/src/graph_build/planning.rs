use super::{checks, FileFacts, HashMap, InternalWorker, JobKey, Path, PathBuf};
use crate::extract_model::QueueLibrary;
use crate::types::QueueKey;
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use std::collections::HashSet;

type DependencyScope<'a> = &'a dyn Fn(crate::QueueSide, &Path) -> bool;

/// Keep uncertain matches in the planning projection. Checks need evidence
/// that a job is handled, whereas a test needs only a possible route.
pub fn visit_jobs(
    root: &Path,
    mut facts: HashMap<PathBuf, FileFacts>,
    resolver: &impl ImportResolverFacade,
    dependency_scope: Option<DependencyScope<'_>>,
    mut visit: impl FnMut(&JobKey, &[&Path], &[&Path], bool),
) {
    let (mut producers, mut workers) =
        crate::resolve::resolve_project(root, &mut facts, resolver, &crate::EmptyTestScope);
    // Dependency queries already have their own dashboard projection. Add
    // only proven calls of returned senders, within the declared file scope.
    if let Some(in_scope) = dependency_scope {
        producers.retain(|producer| {
            let site = &producer.site;
            in_scope(crate::QueueSide::Enqueues, &site.file)
                && site.job.as_ref().is_some_and(|job| {
                    facts[&site.file].returned.resolved.contains_key(&(
                        site.line,
                        site.binding.clone(),
                        job.clone(),
                    ))
                })
        });
        workers.retain(|worker| in_scope(crate::QueueSide::Workers, &worker.site.file));
    }
    let mut dynamic = HashMap::<_, Vec<_>>::new();
    let mut dynamic_glide = HashSet::new();
    for producer in &producers {
        if let (Some(queue), None) = (&producer.queue, &producer.site.job) {
            if producer.library == Some(QueueLibrary::GlideMq) {
                dynamic_glide.insert(queue.clone());
            }
            dynamic
                .entry(queue)
                .or_default()
                .push(producer.site.file.as_path());
        }
    }
    let named = checks::index_producers(&producers);
    let mut destinations = HashMap::<_, Vec<_>>::new();
    for worker in &mut workers {
        if worker.site.library == Some(QueueLibrary::GlideMq) {
            if let Some(queue) = &worker.queue {
                dynamic_glide.insert(queue.clone());
            }
        }
        if dependency_scope.is_none() {
            include_unreadable_dispatch(worker);
        }
        let Some(queue) = &worker.queue else { continue };
        if dynamic.contains_key(queue) {
            let targets = destinations.entry(queue).or_default();
            targets.push(worker.site.file.as_path());
            targets.extend(worker.site.processor_file.as_deref());
            let alternatives = &worker.alternative_targets;
            targets.extend(alternatives.all.iter().map(PathBuf::as_path));
            targets.extend(
                alternatives
                    .literal
                    .values()
                    .flatten()
                    .map(PathBuf::as_path),
            );
        }
    }
    for (queue, mut targets) in destinations {
        let job = dynamic_job(queue, &named);
        targets.sort_unstable();
        targets.dedup();
        visit(
            &job,
            &dynamic[queue],
            &targets,
            dynamic_glide.contains(queue),
        );
    }

    let workers = checks::index_workers(&workers, named.keys(), &facts);
    for (job, sites) in named {
        let Some(matches) = workers.get(&job) else {
            continue;
        };
        let sources: Vec<_> = sites.iter().map(|p| p.site.file.as_path()).collect();
        let mut targets = Vec::new();
        for worker in matches {
            targets.push(worker.site.file.as_path());
            targets.extend(worker.processor_targets(&job.job).map(PathBuf::as_path));
        }
        targets.sort_unstable();
        targets.dedup();
        let glide_backed = sites
            .iter()
            .any(|producer| producer.library == Some(QueueLibrary::GlideMq))
            || matches
                .iter()
                .any(|worker| worker.site.library == Some(QueueLibrary::GlideMq));
        visit(&job, &sources, &targets, glide_backed);
    }
}

fn include_unreadable_dispatch(worker: &mut InternalWorker) {
    if worker.site.broadcast && worker.site.subjects_unreadable {
        worker.site.subjects_unreadable = false;
        worker.site.subjects.clear();
        worker.site.wildcard = true;
    }
    let site = &worker.site;
    if site.dispatch_uncertain || site.jobs.is_empty() {
        let targets = &mut worker.alternative_targets;
        targets.all.append(&mut targets.uncertain);
        targets
            .all
            .push(site.processor_file.as_ref().unwrap_or(&site.file).clone());
    }
}

/// A literal job can itself be called "<dynamic>". Never let its producers
/// share the synthetic node that reaches every processor on this queue.
fn dynamic_job<T>(queue: &QueueKey, named: &HashMap<JobKey, T>) -> JobKey {
    let mut key = JobKey {
        queue_file: queue.queue_file.clone(),
        queue_name: queue.queue_name.clone(),
        job: "<dynamic>".to_owned(),
    };
    while named.contains_key(&key) {
        key.job.push('*');
    }
    key
}
