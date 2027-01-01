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
