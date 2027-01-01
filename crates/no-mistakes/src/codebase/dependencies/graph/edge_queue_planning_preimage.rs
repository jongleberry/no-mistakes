/// The removed side is the registration context that resolution must see. Add
/// live producers so enqueue sites introduced or retained by the checkout can
/// still reach that context. Their `worker_index` refers to live worker order,
/// so it is cleared rather than reinterpreted against the preimage's order.
fn preimage_with_live_producers(
    preimage: &no_mistakes_queue_engine::extract::FileFacts,
    current: &no_mistakes_queue_engine::extract::FileFacts,
) -> no_mistakes_queue_engine::extract::FileFacts {
    let mut merged = preimage.clone();
    merge_current_workers(&mut merged, current);
    for producer in &current.producers {
        let mut producer = producer.clone();
        producer.worker_index = None;
        merged.producers.push(producer);
    }
    merged
}

/// Union the checkout's dispatch into the matching removed-side registration.
/// Preimage worker order is never sorted or rewritten: producer ownership,
/// processor alternatives, and local all-job markers index into that order.
fn merge_current_workers(
    merged: &mut no_mistakes_queue_engine::extract::FileFacts,
    current: &no_mistakes_queue_engine::extract::FileFacts,
) {
    for (current_index, current_worker) in current.workers.iter().enumerate() {
        let index = merged
            .workers
            .iter()
            .position(|worker| same_worker_registration(worker, current_worker))
            .unwrap_or_else(|| {
                merged.workers.push(current_worker.clone());
                merged.workers.len() - 1
            });
        if let Some(modules) = current.processor_alternatives.get(&current_index) {
            merged
                .processor_alternatives
                .entry(index)
                .or_default()
                .extend(modules.iter().cloned());
        }
        if current.local_all_jobs.contains(&current_index) {
            merged.local_all_jobs.insert(index);
        }
        let worker = &mut merged.workers[index];
        for job in &current_worker.jobs {
            if !worker.jobs.contains(job) {
                worker.jobs.push(job.clone());
            }
        }
        for job in &current_worker.job_imports {
            if !worker.job_imports.contains(job) {
                worker.job_imports.push(job.clone());
            }
        }
        worker.dynamic_dispatch |= current_worker.dynamic_dispatch;
        worker.wildcard |= current_worker.wildcard;
    }
}

fn same_worker_registration(
    left: &no_mistakes_queue_engine::extract_model::WorkerSite,
    right: &no_mistakes_queue_engine::extract_model::WorkerSite,
) -> bool {
    left.line == right.line
        && match (&left.queue_name, &right.queue_name) {
            (Some(left), Some(right)) => left == right,
            (None, None) => left.queue_name_import == right.queue_name_import,
            _ => false,
        }
}

/// If a removed side cannot even be decoded, do not let the live file's exact
/// dispatch narrow routes that may have existed before the diff. The broad
/// target is intentionally conservative and stays inside this planning input.
fn make_dispatch_uncertain(facts: &mut no_mistakes_queue_engine::extract::FileFacts) {
    for worker in &mut facts.workers {
        worker.jobs.clear();
        worker.job_imports.clear();
        worker.dynamic_dispatch = true;
        worker.dispatch_uncertain = true;
    }
}
