use super::{
    add_matched_job, checks, file_scope, HashMap, InternalProducer, InternalWorker, JobKey, Path,
    RelationshipEdge, TestScopeMatcher,
};

/// Candidates participate only in traversal. They cannot prove a match or a cycle.
#[derive(Default)]
pub struct PossibleSites {
    pub producers: Vec<InternalProducer>,
    pub workers: Vec<InternalWorker>,
}

impl PossibleSites {
    pub(super) fn add_relationships(
        &self,
        root: &Path,
        producers: &HashMap<JobKey, Vec<&InternalProducer>>,
        workers: &HashMap<JobKey, Vec<&InternalWorker>>,
        scope: &dyn TestScopeMatcher,
        edges: &mut Vec<RelationshipEdge>,
    ) {
        let mut candidates = checks::index_producers(&self.producers);
        let mut subscriptions = HashMap::<_, Vec<_>>::new();
        for (job, worker) in self.workers.iter().flat_map(InternalWorker::job_keys) {
            candidates.entry(job.clone()).or_default();
            subscriptions.entry(job).or_default().push(worker);
        }
        for (job, mut sends) in candidates {
            sends.extend(producers.get(&job).into_iter().flatten().copied());
            let mut receives = subscriptions.remove(&job).unwrap_or_default();
            receives.extend(workers.get(&job).into_iter().flatten().copied());
            if let Some((p, w)) = file_scope::matched_job(root, &sends, &receives, false, scope) {
                add_matched_job(root, &job, &p, &w, scope, edges);
            }
        }
    }
}
