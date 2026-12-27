use crate::extract::FileFacts;
use crate::file_scope;
use crate::graph_model::{
    dedup_sorted, diagnostics, node_name, InternalProducer, InternalWorker, ProjectReport,
};
use crate::source::relative_string;
use crate::types::{Edge, EdgeKind, JobKey, QueueJobNode, RelationshipEdge, RelationshipNode};
use crate::{QueueSide, TestScopeMatcher};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[path = "graph_checks.rs"]
mod checks;

pub fn build_report<S: TestScopeMatcher>(
    root: &Path,
    producers: Vec<InternalProducer>,
    workers: Vec<InternalWorker>,
    facts: &HashMap<PathBuf, FileFacts>,
    test_scope: &S,
) -> ProjectReport {
    build_report_and_relationships(root, producers, workers, facts, test_scope).0
}

pub fn build_report_and_relationships<S: TestScopeMatcher>(
    root: &Path,
    mut producers: Vec<InternalProducer>,
    mut workers: Vec<InternalWorker>,
    facts: &HashMap<PathBuf, FileFacts>,
    test_scope: &S,
) -> (ProjectReport, Vec<RelationshipEdge>) {
    let producer_index = checks::index_producers(&producers);
    let worker_index = checks::index_workers(&workers, producer_index.keys(), facts);
    let wildcards = checks::wildcard_queues(&workers);
    let scoped_wildcards = checks::wildcard_queues(
        workers
            .iter()
            .filter(|worker| file_scope::worker_in_scope(root, worker, test_scope)),
    );
    let field_only = crate::factory_resolve::field_only_queue_names(facts);
    let mut relationships = Vec::new();
    let mut unjudged = std::collections::HashSet::new();
    let (mut check, mut report_diagnostics) =
        crate::single_flight::findings(root, &producer_index, &workers, test_scope);
    report_diagnostics.extend(diagnostics(root, facts, &producers, &workers, test_scope));
    for (job, producers_for_job) in &producer_index {
        let workers_for_job = worker_index.get(job).cloned().unwrap_or_default();
        if workers_for_job.is_empty() && !wildcards.contains(&checks::queue_key(job)) {
            checks::record_unmatched_producers(
                root,
                producers_for_job,
                &checks::UnreadableWorkers::new(root, job, &workers, &field_only),
                test_scope,
                &mut check,
                &mut report_diagnostics,
            );
            continue;
        }
        let scoped = file_scope::matched_job(
            root,
            producers_for_job,
            &workers_for_job,
            scoped_wildcards.contains(&checks::queue_key(job)),
            test_scope,
        );
        if let Some((producers_in, workers_in)) = scoped {
            let live = |p: &&InternalProducer| !test_scope.is_match(root, &p.site.file);
            if workers_in.is_empty() && producers_in.iter().any(live) {
                unjudged.insert(checks::queue_key(job));
            }
            add_matched_job(
                root,
                job,
                &producers_in,
                &workers_in,
                test_scope,
                &mut relationships,
            );
        }
    }
    report_diagnostics.extend(crate::graph_notes::abstentions(
        root, facts, &workers, test_scope, &unjudged,
    ));
    check.extend(checks::unmatched_workers(
        root,
        &workers,
        &producer_index,
        &producers,
        &field_only,
        test_scope,
        &mut report_diagnostics,
    ));
    let (job_state_checks, job_state_diagnostics) =
        crate::job_state::findings_and_diagnostics(root, facts, test_scope);
    check.extend(job_state_checks);
    let mut producer_diagnostics = job_state_diagnostics;
    check.extend(crate::job_options::local_checks(root, facts, test_scope));
    check.extend(crate::cycles::queue_cycles(
        root, &producers, &workers, test_scope,
    ));
    let (dedup_checks, dedup_diagnostics) =
        crate::rate_limit::findings(root, &producers, &workers, facts, test_scope);
    check.extend(dedup_checks);
    let mut check = dedup_sorted(check);
    check.extend(crate::priority_mix::mixed_priority_findings(
        root,
        &producers,
        facts,
        test_scope,
        &mut producer_diagnostics,
    ));
    file_scope::retain_findings(&mut check, test_scope);
    check.sort();
    file_scope::retain_diagnostics(&mut producer_diagnostics, QueueSide::Enqueues, test_scope);
    report_diagnostics.extend(producer_diagnostics);
    report_diagnostics.extend(dedup_diagnostics);
    workers.retain(|worker| crate::factory_coverage::visible_worker(facts, worker));
    producers.retain(|producer| crate::factory_coverage::visible_producer(facts, producer));
    let mut report = ProjectReport {
        producers: file_scope::public_producers(root, &producers, test_scope),
        workers: file_scope::public_workers(root, &workers, test_scope),
        jobs: public_jobs(root, &relationships),
        edges: public_edges(root, &relationships),
        diagnostics: dedup_sorted(report_diagnostics),
        check,
    };
    report.producers.sort();
    report.workers.sort();
    (report, relationships)
}

fn add_matched_job(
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

fn public_jobs(root: &Path, relationships: &[RelationshipEdge]) -> Vec<QueueJobNode> {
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

fn public_edges(root: &Path, relationships: &[RelationshipEdge]) -> Vec<Edge> {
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
