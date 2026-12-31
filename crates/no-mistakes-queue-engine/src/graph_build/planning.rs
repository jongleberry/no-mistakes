use super::{checks, FileFacts, HashMap, JobKey, Path, PathBuf};
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;

/// Reuse the queue check's job matching, but retain both the registration and
/// the callback. Editing either can change what happens to a producer's job.
pub fn visit_jobs(
    root: &Path,
    mut facts: HashMap<PathBuf, FileFacts>,
    resolver: &impl ImportResolverFacade,
    mut visit: impl FnMut(&JobKey, &[&Path], &[&Path]),
) {
    let (producers, workers) =
        crate::resolve::resolve_project(root, &mut facts, resolver, &crate::EmptyTestScope);
    let producers = checks::index_producers(&producers);
    let workers = checks::index_workers(&workers, producers.keys(), &facts);
    for (job, sites) in producers {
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
        visit(&job, &sources, &targets);
    }
}
