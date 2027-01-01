use crate::extract::FileFacts;
use crate::graph_model::{
    dedup_sorted, diagnostics, node_name, InternalProducer, InternalWorker, ProjectReport,
};
use crate::source::relative_string;
use crate::types::{Edge, EdgeKind, JobKey, QueueJobNode, RelationshipEdge, RelationshipNode};
use crate::{file_scope, graph_notes::abstentions, QueueSide, TestScopeMatcher};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[path = "graph_checks.rs"]
mod checks;
pub mod planning;
#[path = "graph_possible.rs"]
mod possible;
pub use possible::PossibleSites;

pub fn build_report<S: TestScopeMatcher>(
    root: &Path,
    producers: Vec<InternalProducer>,
    workers: Vec<InternalWorker>,
    facts: &HashMap<PathBuf, FileFacts>,
    test_scope: &S,
) -> ProjectReport {
    build_report_and_relationships(
        root,
        producers,
        workers,
        facts,
        test_scope,
        &PossibleSites::default(),
    )
    .0
}

pub fn build_report_and_relationships<S: TestScopeMatcher>(
    root: &Path,
    mut producers: Vec<InternalProducer>,
    mut workers: Vec<InternalWorker>,
    facts: &HashMap<PathBuf, FileFacts>,
    test_scope: &S,
    possible: &PossibleSites,
) -> (ProjectReport, Vec<RelationshipEdge>) {
    let candidates = PossibleSites::take_possible(&mut producers);
    let possible_jobs = checks::index_producers(&candidates.producers);
    let producer_index = checks::index_producers(&producers);
    let worker_index = checks::index_workers(
        &workers,
        producer_index.keys().chain(
            possible_jobs
                .keys()
                .filter(|job| !producer_index.contains_key(*job)),
        ),
        facts,
    );
    let wildcards = checks::wildcard_workers(&workers);
    let scoped_wildcards = checks::wildcard_workers(
        workers
            .iter()
            .filter(|worker| file_scope::worker_in_scope(root, worker, test_scope)),
    );
    let field_only = crate::factory_resolve::field_only_queue_names(facts);
    let mut relationships = Vec::new();
    let mut unjudged = HashMap::<_, Vec<_>>::new();
    let (mut check, mut notes) =
        crate::single_flight::findings(root, &producer_index, &workers, test_scope);
    notes.extend(diagnostics(root, facts, &producers, &workers, test_scope));
    for (job, producers_for_job) in &producer_index {
        let key = checks::queue_key(job);
        let workers_for_job = worker_index.get(job).cloned().unwrap_or_default();
        if workers_for_job.is_empty() && !checks::wildcard_covers_job(&wildcards, &key, &job.job) {
            checks::record_unmatched_producers(
                root,
                producers_for_job,
                &checks::UnreadableWorkers::new(root, job, &workers, &field_only),
                test_scope,
                &mut check,
                &mut notes,
            );
            continue;
        }
        if workers_for_job.is_empty() {
            let live = producers_for_job.iter().copied().filter(|p| {
                !test_scope.is_match(root, &p.site.file)
                    && file_scope::judges_unmatched_producer(root, p, test_scope)
            });
            unjudged.entry(key.clone()).or_default().extend(live);
        }
        let scoped = file_scope::matched_job(
            root,
            producers_for_job,
            &workers_for_job,
            checks::wildcard_covers_job(&scoped_wildcards, &key, &job.job),
            test_scope,
        );
        if let Some((producers_in, workers_in)) = scoped {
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
    possible.add_relationships(
        root,
        possible_jobs,
        &producer_index,
        &worker_index,
        test_scope,
        &mut relationships,
    );
    notes.extend(abstentions(root, facts, &workers, test_scope, &unjudged));
    check.extend(checks::unmatched_workers(
        root,
        &workers,
        &producer_index,
        &producers,
        &field_only,
        test_scope,
        &mut notes,
    ));
    let (job_state_checks, mut producer_diagnostics) =
        crate::job_state::findings_and_diagnostics(root, facts, test_scope);
    check.extend(job_state_checks);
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
    notes.extend(producer_diagnostics);
    notes.extend(dedup_diagnostics);
    workers.retain(|worker| crate::factory_coverage::visible_worker(facts, worker));
    producers.retain(|producer| crate::factory_coverage::visible_producer(facts, producer));
    let mut report = ProjectReport {
        producers: file_scope::public_producers(root, &producers, test_scope),
        workers: file_scope::public_workers(root, &workers, test_scope),
        jobs: public_jobs(root, &relationships),
        edges: public_edges(root, &relationships),
        diagnostics: dedup_sorted(notes),
        check,
    };
    report.producers.sort();
    report.workers.sort();
    relationships.sort_unstable();
    relationships.dedup();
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

#[path = "graph_projection.rs"]
mod projection;
pub use projection::public_node;
use projection::{public_edges, public_jobs};
