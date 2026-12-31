use super::{
    cli_allows, language_producer, language_worker, matching_cluster, topic_identity, GlobSet,
    LanguageSites, Path, PathBuf, QueueGlobMatchers,
};
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::lang_frontends::kafka::KafkaFile;
use crate::codebase::lang_frontends::{scan_kafka_file, scan_kafka_ts_fallback};
use crate::queue::{relative_string, Diagnostic, DiagnosticKind, Severity};

pub(super) fn extend_kafka(
    root: &Path,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    ts_facts: Option<&dyn TsFactLookup>,
    globs: &QueueGlobMatchers,
    cli_filter: Option<&GlobSet>,
    sites: &mut LanguageSites,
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
        if matches!(KafkaFile::from_path(path), KafkaFile::TypeScript) {
            let owned;
            let kafka = match ts_facts
                .and_then(|lookup| lookup.get_ts_facts(path))
                .and_then(|file| file.kafka_ts.as_ref())
            {
                Some(prepared) => prepared,
                None => {
                    let Some(scanned) = scan_kafka_ts_fallback(path, sources) else {
                        continue;
                    };
                    owned = scanned;
                    &owned
                }
            };
            push_ts_kafka(root, path, enqueue.as_ref(), worker.as_ref(), kafka, sites);
            continue;
        }
        let Some((prod, cons)) = scan_kafka_file(path, sources) else {
            continue;
        };
        if let Some(cluster) = enqueue {
            for topic in prod {
                sites
                    .producers
                    .push(language_producer(root, path, &topic, cluster.as_deref()));
            }
        }
        if let Some(cluster) = worker {
            for topic in cons {
                sites
                    .workers
                    .push(language_worker(root, path, &topic, cluster.as_deref()));
            }
        }
    }
}

fn push_ts_kafka(
    root: &Path,
    path: &Path,
    enqueue: Option<&Option<String>>,
    worker: Option<&Option<String>>,
    kafka: &crate::codebase::lang_frontends::KafkaTsFacts,
    sites: &mut LanguageSites,
) {
    if let Some(cluster) = enqueue {
        for topic in &kafka.produces {
            sites
                .producers
                .push(language_producer(root, path, topic, cluster.as_deref()));
        }
        for (line, topic) in &kafka.unanalyzable {
            let identity = topic_identity(cluster.as_deref(), topic);
            sites.gaps.block_job("unmatched-worker", identity.clone());
            sites.gaps.push_note(Diagnostic {
                severity: Severity::Warning,
                file: relative_string(root, path),
                line: *line,
                kind: DiagnosticKind::KafkaGap,
                message: format!(
                    "Cannot determine whether the receiver of .send({topic:?}) is a Kafka client. unmatched-worker cannot be judged for topic `{identity}`."
                ),
            });
        }
    }
    if let Some(cluster) = worker {
        for topic in &kafka.consumes {
            sites
                .workers
                .push(language_worker(root, path, topic, cluster.as_deref()));
        }
    }
}
