use super::super::{queue_key, topic_identity, LanguageSites, DEFAULT_CLUSTER};
use super::{PendingConsume, PendingProduce};
use crate::codebase::lang_frontends::KafkaAbstainReason;
use crate::queue::{relative_string, Diagnostic, DiagnosticKind, Severity};
use std::collections::BTreeSet;
use std::path::Path;

pub(super) fn emit_gaps(
    root: &Path,
    sites: &mut LanguageSites,
    worker_topics: &BTreeSet<(String, String)>,
    producer_topics: &BTreeSet<(String, String)>,
    pending_produces: Vec<PendingProduce>,
    pending_consumes: Vec<PendingConsume>,
) {
    for (path, line, topic, reason, cluster) in pending_produces {
        let qname = cluster.as_deref().unwrap_or(DEFAULT_CLUSTER).to_string();
        let identity = topic_identity(cluster.as_deref(), &topic);
        sites
            .gaps
            .possible
            .producers
            .push(super::super::language_producer(
                root,
                &path,
                &topic,
                cluster.as_deref(),
            ));
        if !worker_topics.contains(&(qname.clone(), identity.clone())) {
            continue;
        }
        let qfile = relative_string(root, &queue_key(root, cluster.as_deref()).queue_file);
        sites
            .gaps
            .block_queue_job("unmatched-worker", qfile, qname, identity.clone());
        let message = match reason {
            KafkaAbstainReason::Receiver => format!(
                "Cannot determine whether the receiver of .send({topic:?}) is a Kafka client. unmatched-worker cannot be judged for topic `{identity}`."
            ),
            KafkaAbstainReason::TopicSpread => format!(
                "A spread or computed key after `topic` in .send({{ topic: {topic:?}, ... }}) may override the topic. unmatched-worker cannot be judged for topic `{identity}`."
            ),
        };
        sites.gaps.push_note(Diagnostic {
            severity: Severity::Warning,
            file: relative_string(root, &path),
            line,
            kind: DiagnosticKind::KafkaGap,
            message,
        });
    }
    for (path, line, topic, cluster) in pending_consumes {
        let qname = cluster.as_deref().unwrap_or(DEFAULT_CLUSTER).to_string();
        let identity = topic_identity(cluster.as_deref(), &topic);
        sites
            .gaps
            .possible
            .workers
            .push(super::super::language_worker(
                root,
                &path,
                &topic,
                cluster.as_deref(),
            ));
        if !producer_topics.contains(&(qname.clone(), identity.clone())) {
            continue;
        }
        let qfile = relative_string(root, &queue_key(root, cluster.as_deref()).queue_file);
        sites
            .gaps
            .block_queue_job("unmatched-producer", qfile, qname, identity.clone());
        sites.gaps.push_note(Diagnostic {
            severity: Severity::Warning,
            file: relative_string(root, &path),
            line,
            kind: DiagnosticKind::KafkaGap,
            message: format!(
                "A spread or computed key after `topic`/`topics` in .subscribe() may override `{topic}`. unmatched-producer cannot be judged for topic `{identity}`."
            ),
        });
    }
}
