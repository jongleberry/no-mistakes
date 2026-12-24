/// `(source_file, queue_def_file, queue_name, job_name)`
type EnqueueSite = (PathBuf, PathBuf, String, String);
/// `(worker_file, queue_def_file, queue_name, processor_file, job_names)`
type WorkerSite = (PathBuf, PathBuf, String, PathBuf, Vec<String>);

/// A job is matched when it has both an enqueue site and a worker on the same
/// queue. Each match becomes a `QueueJob` node with its edges.
fn matched_queue_relationships(
    enqueue_sites: &[EnqueueSite],
    worker_sites: &[WorkerSite],
    interner: &PathInterner,
) -> Vec<DashboardQueueRelationship> {
    // Index: (queue_def, queue_name, job) → [enqueue_files]
    let mut enqueue_index: HashMap<(&Path, &str, &str), Vec<&Path>> = HashMap::new();
    for (source, queue_def, queue, job) in enqueue_sites {
        enqueue_index
            .entry((queue_def, queue, job))
            .or_default()
            .push(source);
    }

    let mut relationships = Vec::new();
    for (worker_file, queue_def, queue, processor_file, job_names) in worker_sites {
        for job in job_names {
            let key = (queue_def.as_path(), queue.as_str(), job.as_str());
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
