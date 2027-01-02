#[path = "kafka_gaps.rs"]
mod gaps;

use super::{
    cli_allows, language_producer, language_worker, matching_cluster, topic_identity, GlobSet,
    LanguageSites, Path, PathBuf, QueueGlobMatchers, DEFAULT_CLUSTER,
};
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::lang_frontends::kafka::KafkaFile;
use crate::codebase::lang_frontends::{
    scan_kafka_file, scan_kafka_ts_fallback, KafkaAbstainReason,
};
use std::collections::BTreeSet;

type PendingProduce = (PathBuf, usize, String, KafkaAbstainReason, Option<String>);
type PendingConsume = (PathBuf, usize, String, Option<String>);

#[derive(Default)]
struct KafkaCollection {
    worker_topics: BTreeSet<(String, String)>,
    producer_topics: BTreeSet<(String, String)>,
    pending_produces: Vec<PendingProduce>,
    pending_consumes: Vec<PendingConsume>,
}

pub(super) fn extend_kafka(
    root: &Path,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    ts_facts: Option<&dyn TsFactLookup>,
    globs: &QueueGlobMatchers,
    cli_filter: Option<&GlobSet>,
    sites: &mut LanguageSites,
) {
    let mut acc = KafkaCollection::default();
    let mut packages = crate::codebase::lang_frontends::GoPackages::new(all_files);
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
            collect_ts_kafka(
                root,
                path,
                enqueue.as_ref(),
                worker.as_ref(),
                kafka,
                sites,
                &mut acc,
            );
            continue;
        }
        let Some(scan) = scan_kafka_file(path, sources, &mut packages) else {
            continue;
        };
        if let Some(cluster) = enqueue {
            for topic in scan.produces {
                push_producer(
                    root,
                    path,
                    &topic,
                    cluster.as_deref(),
                    sites,
                    &mut acc.producer_topics,
                );
            }
        }
        if let Some(cluster) = worker {
            for (line, topic) in scan.unresolved {
                gaps::unresolved_receiver(root, sites, path, line, &topic, cluster.as_deref());
            }
            for topic in scan.consumes {
                push_worker(
                    root,
                    path,
                    &topic,
                    scan.consumer_lines.get(&topic).copied(),
                    cluster.as_deref(),
                    sites,
                    &mut acc.worker_topics,
                );
            }
        }
    }
    gaps::emit_gaps(
        root,
        sites,
        &acc.worker_topics,
        &acc.producer_topics,
        acc.pending_produces,
        acc.pending_consumes,
    );
}

fn collect_ts_kafka(
    root: &Path,
    path: &Path,
    enqueue: Option<&Option<String>>,
    worker: Option<&Option<String>>,
    kafka: &crate::codebase::lang_frontends::KafkaTsFacts,
    sites: &mut LanguageSites,
    acc: &mut KafkaCollection,
) {
    if let Some(cluster) = enqueue {
        for topic in &kafka.produces {
            push_producer(
                root,
                path,
                topic,
                cluster.as_deref(),
                sites,
                &mut acc.producer_topics,
            );
        }
        for &(line, ref topic, reason) in &kafka.unanalyzable {
            acc.pending_produces.push((
                path.to_path_buf(),
                line,
                topic.clone(),
                reason,
                cluster.clone(),
            ));
        }
    }
    if let Some(cluster) = worker {
        for topic in &kafka.consumes {
            push_worker(
                root,
                path,
                topic,
                kafka.consumer_lines.get(topic).copied(),
                cluster.as_deref(),
                sites,
                &mut acc.worker_topics,
            );
        }
        for &(line, ref topic) in &kafka.unanalyzable_consumes {
            acc.pending_consumes
                .push((path.to_path_buf(), line, topic.clone(), cluster.clone()));
        }
    }
}

fn push_producer(
    root: &Path,
    path: &Path,
    topic: &str,
    cluster: Option<&str>,
    sites: &mut LanguageSites,
    seen: &mut BTreeSet<(String, String)>,
) {
    let qname = cluster.unwrap_or(DEFAULT_CLUSTER).to_string();
    seen.insert((qname, topic_identity(cluster, topic)));
    sites
        .producers
        .push(language_producer(root, path, topic, cluster));
}

fn push_worker(
    root: &Path,
    path: &Path,
    topic: &str,
    line: Option<usize>,
    cluster: Option<&str>,
    sites: &mut LanguageSites,
    seen: &mut BTreeSet<(String, String)>,
) {
    let qname = cluster.unwrap_or(DEFAULT_CLUSTER).to_string();
    seen.insert((qname, topic_identity(cluster, topic)));
    use crate::queue::graph_model::WorkerCheck;
    let mut worker = language_worker(root, path, topic, cluster);
    worker.check = match topic {
        "__consumer_offsets" | "__transaction_state" => WorkerCheck::BrokerProduced,
        _ => line.map_or(WorkerCheck::Site, WorkerCheck::Call),
    };
    sites.workers.push(worker);
}
