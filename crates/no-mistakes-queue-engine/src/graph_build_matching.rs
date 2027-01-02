use crate::graph_model::{InternalProducer, InternalWorker};
use crate::types::{EdgeKind, JobKey, RelationshipEdge, RelationshipNode};
use std::path::Path;

pub(super) fn add_matched_job(
    root: &Path,
    job: &JobKey,
    producers: &[&InternalProducer],
    workers: &[&InternalWorker],
    test_scope: &dyn crate::TestScopeMatcher,
    relationships: &mut Vec<RelationshipEdge>,
) {
    let node = RelationshipNode::Job(job.clone());
    relationships.extend(
        producers
            .iter()
            .filter(|producer| !test_scope.is_match(root, &producer.site.file))
            .map(|producer| RelationshipEdge {
                from: RelationshipNode::File(producer.site.file.clone()),
                to: node.clone(),
                kind: EdgeKind::QueueEnqueue,
            }),
    );
    relationships.extend(
        workers
            .iter()
            .filter(|worker| !test_scope.is_match(root, &worker.site.file))
            .flat_map(|worker| worker.processor_targets(&job.job))
            .map(|file| RelationshipEdge {
                from: node.clone(),
                to: RelationshipNode::File(file.clone()),
                kind: EdgeKind::QueueWorker,
            }),
    );
}
