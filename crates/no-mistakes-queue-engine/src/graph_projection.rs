use super::{dedup_sorted, node_name, relative_string, Edge, Path, QueueJobNode, RelationshipEdge};
use crate::types::RelationshipNode;
pub(super) fn public_jobs(root: &Path, relationships: &[RelationshipEdge]) -> Vec<QueueJobNode> {
    dedup_sorted(
        relationships
            .iter()
            .flat_map(|edge| [&edge.from, &edge.to])
            .filter_map(|node| match node {
                RelationshipNode::File(_) => None,
                RelationshipNode::Job(job) => Some(QueueJobNode {
                    queue_file: relative_string(root, &job.queue_file),
                    queue_name: job.queue_name.clone(),
                    job: job.job.clone(),
                }),
            })
            .collect(),
    )
}

pub(super) fn public_edges(root: &Path, relationships: &[RelationshipEdge]) -> Vec<Edge> {
    dedup_sorted(
        relationships
            .iter()
            .map(|edge| Edge {
                from: public_node(root, &edge.from),
                to: public_node(root, &edge.to),
                kind: edge.kind,
            })
            .collect(),
    )
}

pub fn public_node(root: &Path, node: &RelationshipNode) -> String {
    match node {
        RelationshipNode::File(file) => relative_string(root, file),
        RelationshipNode::Job(job) => node_name(root, job),
    }
}
