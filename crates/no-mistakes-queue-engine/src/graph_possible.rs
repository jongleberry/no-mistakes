use super::{
    add_matched_job, file_scope, HashMap, InternalProducer, InternalWorker, JobKey, Path,
    RelationshipEdge, TestScopeMatcher,
};

/// Candidates participate only in traversal. They cannot prove a match or a cycle.
#[derive(Default)]
pub struct PossibleSites {
    pub producers: Vec<InternalProducer>,
    pub workers: Vec<InternalWorker>,
}

impl PossibleSites {
    // Keep the literal pair for traversal. Either key can change at runtime,
    // so the check pass sees an unresolved send and abstains on dead workers.
    pub(super) fn take_flows(producers: &mut [InternalProducer]) -> Self {
        let mut possible = Self::default();
        for producer in producers {
            if matches!(
                producer.site.binding,
                crate::extract_model::ProducerBinding::PossibleFlow(_)
            ) {
                possible.producers.push(producer.clone());
                producer.queue = None;
                producer.site.job = None;
                producer.site.worker_index = None;
            }
        }
        possible
    }

    pub(super) fn add_relationships<'a>(
        &'a self,
        root: &Path,
        mut candidates: HashMap<JobKey, Vec<&'a InternalProducer>>,
        producers: &HashMap<JobKey, Vec<&'a InternalProducer>>,
        workers: &HashMap<JobKey, Vec<&InternalWorker>>,
        scope: &dyn TestScopeMatcher,
        edges: &mut Vec<RelationshipEdge>,
    ) {
        for (job, producer) in self.producers.iter().filter_map(InternalProducer::job_key) {
            candidates.entry(job).or_default().push(producer);
        }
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
