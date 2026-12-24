/// A queue: its definition file and its name.
type QueueId = (PathBuf, String);

struct EnqueueSite {
    file: PathBuf,
    queue: QueueId,
    job: String,
}

struct WorkerSite {
    file: PathBuf,
    queue: QueueId,
    processors: PathBuf,
    jobs: Vec<String>,
}

/// The edges of each job that has both an enqueue and a worker on one queue.
///
/// The job node does not name its queue. So two queues of one file still share
/// a node when both have an enqueue and a worker for a job of the same name.
fn matched_queue_relationships(
    enqueue_sites: &[EnqueueSite],
    worker_sites: &[WorkerSite],
    interner: &PathInterner,
) -> Vec<DashboardQueueRelationship> {
    let mut enqueue_index: HashMap<(&QueueId, &str), Vec<&Path>> = HashMap::new();
    for site in enqueue_sites {
        enqueue_index
            .entry((&site.queue, &site.job))
            .or_default()
            .push(&site.file);
    }

    let mut relationships = Vec::new();
    for worker in worker_sites {
        for job in &worker.jobs {
            let Some(enqueue_files) = enqueue_index.get(&(&worker.queue, job.as_str())) else {
                continue;
            };

            let queue_job = NodeId::queue_job_in(interner, worker.queue.0.clone(), job.clone());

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
                NodeId::file_in(interner, &worker.processors),
                EdgeKind::QueueWorker,
            ));
            if worker.file != worker.processors {
                relationships.push(DashboardQueueRelationship::new(
                    queue_job,
                    NodeId::file_in(interner, &worker.file),
                    EdgeKind::QueueWorker,
                ));
            }
        }
    }
    relationships
}
