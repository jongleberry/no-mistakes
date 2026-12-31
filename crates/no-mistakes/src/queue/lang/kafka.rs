use super::{
    cli_allows, language_producer, language_worker, matching_cluster, GlobSet, InternalProducer,
    InternalWorker, Path, PathBuf, QueueGlobMatchers,
};

pub(super) fn extend_kafka(
    root: &Path,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    globs: &QueueGlobMatchers,
    cli_filter: Option<&GlobSet>,
    producers: &mut Vec<InternalProducer>,
    workers: &mut Vec<InternalWorker>,
) {
    for path in all_files {
        if !cli_allows(root, path, cli_filter) {
            continue;
        }
        let enqueue = matching_cluster(root, path, &globs.enqueues, globs);
        let worker = matching_cluster(root, path, &globs.workers, globs);
        if enqueue.is_none() && worker.is_none() {
            continue;
        }
        let Some(scan) = crate::codebase::lang_frontends::scan_kafka_file(path, sources) else {
            continue;
        };
        if let Some(cluster) = enqueue {
            for topic in scan.produces {
                producers.push(language_producer(root, path, &topic, cluster.as_deref()));
            }
        }
        if let Some(cluster) = worker {
            for line in scan.unresolved {
                let mut unresolved = language_worker(root, path, "", cluster.as_deref());
                unresolved.queue = None;
                unresolved.site.queue_name = None;
                unresolved.site.jobs.clear();
                unresolved.site.line = line;
                workers.push(unresolved);
            }
            for topic in scan.consumes {
                workers.push(language_worker(root, path, &topic, cluster.as_deref()));
            }
        }
    }
}
