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

/// The files that add each job of each queue.
type EnqueueIndex<'s> = FxHashMap<(&'s QueueId, &'s str), Vec<&'s Path>>;

/// The edges of each job that has both an enqueue and a worker on one queue.
fn matched_queue_relationships(
    enqueue_sites: &[EnqueueSite],
    worker_sites: &[WorkerSite],
    interner: &PathInterner,
) -> Vec<DashboardQueueRelationship> {
    let mut enqueue_index: EnqueueIndex<'_> = fx_map();
    for site in enqueue_sites {
        enqueue_index
            .entry((&site.queue, &site.job))
            .or_default()
            .push(&site.file);
    }
    let shared = jobs_of_several_queues(&enqueue_index, worker_sites);

    let mut relationships = Vec::new();
    for worker in worker_sites {
        let (queue_file, queue) = &worker.queue;
        for job in &worker.jobs {
            let Some(enqueue_files) = enqueue_index.get(&(&worker.queue, job.as_str())) else {
                continue;
            };

            let mut queue_job = NodeId::queue_job_in(interner, queue_file, job);
            if shared.contains(&(queue_file.as_path(), job.as_str())) {
                queue_job = queue_job.on_queue(interner, queue);
            }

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

/// The definition files and job names for which two or more queues each have an
/// enqueue and a worker. Decided over all sites, so that no order matters.
fn jobs_of_several_queues<'s>(
    enqueue_index: &EnqueueIndex<'s>,
    worker_sites: &'s [WorkerSite],
) -> FxHashSet<(&'s Path, &'s str)> {
    let mut first_queue: FxHashMap<(&Path, &str), &str> = fx_map();
    let mut shared = fx_set();
    for worker in worker_sites {
        let (queue_file, queue) = &worker.queue;
        for job in &worker.jobs {
            if !enqueue_index.contains_key(&(&worker.queue, job.as_str())) {
                continue;
            }
            let key = (queue_file.as_path(), job.as_str());
            if *first_queue.entry(key).or_insert(queue) != queue {
                shared.insert(key);
            }
        }
    }
    shared
}
