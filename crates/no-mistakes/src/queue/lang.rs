use crate::codebase::lang_frontends::{
    lang_config_from_v2, lang_config_is_empty, matching_cluster, queue_globs_from_v2,
    topic_identity, LangFileFacts, QueueGlobMatchers,
};
use crate::config::v2::NoMistakesConfig;
use crate::queue::extract_model::{ProducerSite, WorkerSite};
use crate::queue::graph_model::{InternalProducer, InternalWorker};
use crate::queue::types::QueueKey;
use globset::GlobSet;
use std::path::{Path, PathBuf};

mod input_failures;

pub(super) const DEFAULT_CLUSTER: &str = "default";

/// The queue code of the files that are not TypeScript or JavaScript.
#[derive(Default)]
pub(super) struct LanguageSites {
    pub(super) producers: Vec<InternalProducer>,
    pub(super) workers: Vec<InternalWorker>,
    /// Files that could not be read. Their failures are recorded already.
    pub(super) failures: Vec<(PathBuf, String)>,
}

pub(super) fn language_queue_sites(
    root: &Path,
    session: &crate::codebase::analysis_session::AnalysisSession,
    config: &NoMistakesConfig,
    cli_filter: Option<&GlobSet>,
) -> anyhow::Result<LanguageSites> {
    let lang = lang_config_from_v2(config);
    let globs = queue_globs_from_v2(config);
    if lang_config_is_empty(&lang) && globs.enqueues.is_empty() && globs.workers.is_empty() {
        return Ok(LanguageSites::default());
    }
    let dataset = session.dataset(root);
    let all_files = dataset.paths_for(root);
    let sources = dataset.sources_for(root);
    let selected_inputs = input_failures::selected_inputs(root, &all_files, &lang, &globs);
    let failures = input_failures::read_failures(&selected_inputs, &sources);
    crate::queue::outcomes::record_source_failures(session, selected_inputs, failures.clone())?;
    let mut producers = Vec::new();
    let mut workers = Vec::new();
    if !lang_config_is_empty(&lang) {
        let collected = session.lang_frontend_facts(root, &all_files, &lang, &sources);
        for map in crate::codebase::lang_frontends::each_lang_map(&collected) {
            for file in map.files.values() {
                extend_file(root, file, &globs, cli_filter, &mut producers, &mut workers);
            }
        }
    }
    if !globs.enqueues.is_empty() || !globs.workers.is_empty() {
        extend_kafka(
            root,
            &all_files,
            &sources,
            &globs,
            cli_filter,
            &mut producers,
            &mut workers,
        );
    }
    Ok(LanguageSites {
        producers,
        workers,
        failures,
    })
}

fn extend_file(
    root: &Path,
    file: &LangFileFacts,
    globs: &QueueGlobMatchers,
    cli_filter: Option<&GlobSet>,
    producers: &mut Vec<InternalProducer>,
    workers: &mut Vec<InternalWorker>,
) {
    if !cli_allows(root, &file.path, cli_filter) {
        return;
    }
    if let Some(cluster) = matching_cluster(root, &file.path, &globs.workers, globs) {
        for (index, job) in file.queue_workers.iter().enumerate() {
            let mut site = language_worker(root, &file.path, job, cluster.as_deref());
            site.site.line = file.worker_lines.get(index).copied().unwrap_or_default();
            workers.push(site);
        }
    }
    if let Some(cluster) = matching_cluster(root, &file.path, &globs.enqueues, globs) {
        for (index, job) in file.queue_enqueues.iter().enumerate() {
            let mut site = language_producer(root, &file.path, job, cluster.as_deref());
            site.site.line = file.enqueue_lines.get(index).copied().unwrap_or_default();
            producers.push(site);
        }
    }
}

fn extend_kafka(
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
        let Some((prod, cons)) = crate::codebase::lang_frontends::scan_kafka_file(path, sources)
        else {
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

fn language_producer(
    root: &Path,
    path: &Path,
    job: &str,
    cluster: Option<&str>,
) -> InternalProducer {
    let identity = topic_identity(cluster, job);
    InternalProducer {
        site: ProducerSite {
            file: path.to_path_buf(),
            line: 0,
            binding: crate::queue::extract_model::ProducerBinding::Named(String::new()),
            job: Some(identity),
            job_import: None,
            raw_job: Some(job.to_string()),
            worker_index: None,
            ordering_key: None,
            self_dedup: false,
            priority: crate::queue::extract_model::EnqueuePriority::Dynamic,
        },
        queue: Some(queue_key(root, cluster)),
        library: None,
    }
}

fn language_worker(root: &Path, path: &Path, job: &str, cluster: Option<&str>) -> InternalWorker {
    InternalWorker {
        site: WorkerSite {
            file: path.to_path_buf(),
            line: 0,
            queue_name: Some(cluster.unwrap_or(DEFAULT_CLUSTER).to_string()),
            queue_name_import: None,
            jobs: vec![topic_identity(cluster, job)],
            job_imports: Vec::new(),
            dynamic_dispatch: false,
            processor_specifier: None,
            processor_file: None,
            sweep_calls: Vec::new(),
            wildcard: false,
            local_processor: false,
            dispatch_read: false,
            dispatch_uncertain: false,
            class_worker: false,
        },
        queue: Some(queue_key(root, cluster)),
        alternative_targets: Default::default(),
        reachable_files: Default::default(),
    }
}

fn queue_key(root: &Path, cluster: Option<&str>) -> QueueKey {
    let name = cluster.unwrap_or(DEFAULT_CLUSTER);
    QueueKey {
        queue_file: no_mistakes_invocation::RepoPath::resolve_os_path(root, name),
        queue_name: name.to_string(),
    }
}

fn cli_allows(root: &Path, path: &Path, filter: Option<&GlobSet>) -> bool {
    filter.is_none_or(|filter| filter.is_match(path.strip_prefix(root).unwrap_or(path)))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "lang_unit_tests.rs"]
mod unit_tests;
