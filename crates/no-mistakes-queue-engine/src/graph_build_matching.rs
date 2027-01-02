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

/// A proven member read replaces the importer's unresolved producer warning.
/// Keep the send visible even when there is no worker endpoint to link.
pub(super) fn add_imported_sends(
    root: &Path,
    job: &JobKey,
    producers: &[&InternalProducer],
    facts: &std::collections::HashMap<std::path::PathBuf, crate::extract::FileFacts>,
    scope: &dyn crate::TestScopeMatcher,
    relationships: &mut Vec<RelationshipEdge>,
) {
    for &producer in producers {
        let crate::extract_model::ProducerBinding::Local(id) = producer.site.binding else {
            continue;
        };
        if facts
            .get(&producer.site.file)
            .is_some_and(|file| file.class_fields.members.origins.contains_key(&id))
            && crate::file_scope::judges_unmatched_producer(root, producer, scope)
        {
            add_matched_job(root, job, &[producer], &[], scope, relationships);
        }
    }
}
