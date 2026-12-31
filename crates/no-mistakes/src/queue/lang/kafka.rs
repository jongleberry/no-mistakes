use super::{
    cli_allows, language_producer, language_worker, matching_cluster, GlobSet, InternalProducer,
    InternalWorker, Path, PathBuf, QueueGlobMatchers,
};

#[expect(
    clippy::too_many_arguments,
    reason = "mirrors queue site collection inputs plus session for shared AST parsing"
)]
pub(super) fn extend_kafka(
    root: &Path,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    session: &crate::codebase::analysis_session::AnalysisSession,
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
        let Some((prod, cons)) = crate::codebase::lang_frontends::scan_kafka_file_in_session(
            path,
            sources,
            Some(session),
        ) else {
            continue;
        };
        if let Some(cluster) = enqueue {
            for topic in prod {
                producers.push(language_producer(root, path, &topic, cluster.as_deref()));
            }
        }
        if let Some(cluster) = worker {
            for topic in cons {
                workers.push(language_worker(root, path, &topic, cluster.as_deref()));
            }
        }
    }
}
