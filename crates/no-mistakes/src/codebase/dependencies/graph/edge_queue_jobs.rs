/// `(source_file, queue_def_file, job_name)`
type EnqueueSite = (PathBuf, PathBuf, String);
/// `(worker_file, queue_def_file, processor_file, job_names)`
type WorkerRegistration = (PathBuf, PathBuf, PathBuf, Vec<String>);

/// Join the enqueue and worker sites that name the same job.
fn queue_job_relationships(
    enqueue_sites: &[EnqueueSite],
    worker_sites: &[WorkerRegistration],
    interner: &PathInterner,
) -> Vec<DashboardQueueRelationship> {
    // Phase 3: Build QueueJob nodes for matched (queue, job) pairs.
    // A job is "matched" if it appears in BOTH an enqueue site AND a worker.
    // Build index: (queue_def, job) → [enqueue_files]
    let mut enqueue_index: HashMap<(PathBuf, String), Vec<PathBuf>> = HashMap::new();
    for (src, queue_def, job) in enqueue_sites {
        enqueue_index
            .entry((queue_def.clone(), job.clone()))
            .or_default()
            .push(src.clone());
    }

    let mut relationships = Vec::new();
    for (worker_file, queue_def, processor_file, job_names) in worker_sites {
        for job in job_names {
            let key = (queue_def.clone(), job.clone());
            let Some(enqueue_files) = enqueue_index.get(&key) else {
                continue;
            };

            let queue_job = NodeId::queue_job_in(interner, queue_def.clone(), job.clone());

            // Enqueue site → QueueJob.
            for enqueue_file in enqueue_files {
                relationships.push(DashboardQueueRelationship::new(
                    NodeId::file_in(interner, enqueue_file),
                    queue_job.clone(),
                    EdgeKind::QueueEnqueue,
                ));
            }

            // QueueJob → processor file.
            relationships.push(DashboardQueueRelationship::new(
                queue_job.clone(),
                NodeId::file_in(interner, processor_file),
                EdgeKind::QueueWorker,
            ));
            if worker_file != processor_file {
                relationships.push(DashboardQueueRelationship::new(
                    queue_job,
                    NodeId::file_in(interner, worker_file),
                    EdgeKind::QueueWorker,
                ));
            }
        }
    }
    relationships
}
